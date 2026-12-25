//! The accounts of streaming platforms, their schedules and the stream details
//! (ACC-01 to ACC-07). Everything that waits for the network runs in a thread, and
//! [`App::keep_answers`] takes the results.

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicBool, Ordering},
        mpsc::{Receiver, Sender, channel},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use serde_json::{Map, Value, json};
use twinframe_core::{Category, Destination, Platform, Settings, StreamDetails};
use twinframe_engine::OutputId;
use twinframe_platforms::{
    Account, Channel, Client, Ingest, Keep, Problem, Prompt, Servers, Upcoming, sign_in,
};

use crate::{
    app::{App, Outcome, text},
    keys,
};

/// What the owner of the app registered at each platform. The build can set these,
/// see `docs/platforms.md`.
fn built_in(platform: Platform) -> Client {
    let (id, secret) = match platform {
        Platform::Twitch => (option_env!("TWINFRAME_TWITCH_CLIENT_ID"), None),
        Platform::YouTube => (
            option_env!("TWINFRAME_GOOGLE_CLIENT_ID"),
            option_env!("TWINFRAME_GOOGLE_CLIENT_SECRET"),
        ),
        Platform::Kick => (
            option_env!("TWINFRAME_KICK_CLIENT_ID"),
            option_env!("TWINFRAME_KICK_CLIENT_SECRET"),
        ),
        Platform::Restream => (
            option_env!("TWINFRAME_RESTREAM_CLIENT_ID"),
            option_env!("TWINFRAME_RESTREAM_CLIENT_SECRET"),
        ),
    };
    let text = |value: Option<&str>| value.unwrap_or_default().trim().to_owned();
    Client {
        id: text(id),
        secret: text(secret),
    }
}

fn account_name(platform: Platform) -> String {
    format!("account-{}", platform.code())
}

fn secret_name(platform: Platform) -> String {
    format!("developer-app-{}", platform.code())
}

enum Answer {
    /// These two have the turn of the sign-in.
    Prompt(u64, Prompt),
    SignedIn(u64, Platform, Result<String, Problem>),
    /// The credential store refused a new token.
    NotKept(String),
    Upcoming(Platform, Result<Vec<Upcoming>, Problem>),
    Ingest {
        destination: u64,
        /// Tells an answer apart from one that nobody waits for any more.
        turn: u64,
        result: Result<Ingest, Problem>,
    },
    /// Whether viewers can see the broadcast of a channel.
    Shown(u64, String, Result<bool, Problem>),
    Sent(Platform, Result<(), Problem>),
    Scheduled(Result<(), Problem>),
    Categories(Platform, String, Result<Vec<Category>, Problem>),
    Channels(Result<Vec<Channel>, Problem>),
}

/// One account that threads share. `None` until the first use.
type Shared = Arc<Mutex<Option<Account>>>;

pub struct Accounts {
    pub servers: Servers,
    shared: BTreeMap<Platform, Shared>,
    /// Threads that delete a token.
    leaving: BTreeMap<Platform, JoinHandle<()>>,
    sender: Sender<Answer>,
    answers: Receiver<Answer>,
    signing_in: Option<SigningIn>,
    /// The streams that wait for a key, each with its turn.
    preparing: BTreeMap<u64, u64>,
    /// Counts the sign-ins and the streams, to know late answers.
    turn: u64,
    schedules: BTreeMap<Platform, Schedule>,
    /// The scheduled stream that each destination goes live to.
    picked: BTreeMap<u64, Upcoming>,
    /// The broadcasts on YouTube that are live.
    broadcasts: BTreeMap<u64, String>,
    /// Those of them that viewers may not see yet.
    hidden: BTreeMap<u64, Hidden>,
    sent: BTreeMap<Platform, Sent>,
    is_scheduling: bool,
    categories: BTreeMap<Platform, (String, Vec<Category>)>,
    channels: Option<Vec<Channel>>,
}

struct SigningIn {
    platform: Platform,
    turn: u64,
    prompt: Option<Prompt>,
    is_cancelled: Arc<AtomicBool>,
}

/// A broadcast that gets the stream, until YouTube shows it to viewers.
struct Hidden {
    broadcast: String,
    /// When to look again. `None` while the answer is on its way.
    next: Option<Instant>,
    looks: u32,
    until: Instant,
}

/// Between two looks at a broadcast.
const LOOK: Duration = Duration::from_secs(5);
/// YouTube normally starts a broadcast alone within the looks before this one.
const STARTING_LOOK: u32 = 4;
/// How long YouTube can take before the user hears about it.
const SHOWN: Duration = Duration::from_secs(120);

#[derive(Default)]
struct Schedule {
    is_loading: bool,
    problem: Option<String>,
    /// `None` before the first answer.
    entries: Option<Vec<Upcoming>>,
}

enum Sent {
    Waiting,
    Done,
    Problem(String),
}

impl Default for Accounts {
    fn default() -> Self {
        let (sender, answers) = channel();
        Self {
            servers: Servers::default(),
            shared: BTreeMap::new(),
            leaving: BTreeMap::new(),
            sender,
            answers,
            signing_in: None,
            preparing: BTreeMap::new(),
            turn: 0,
            schedules: BTreeMap::new(),
            picked: BTreeMap::new(),
            broadcasts: BTreeMap::new(),
            hidden: BTreeMap::new(),
            sent: BTreeMap::new(),
            is_scheduling: false,
            categories: BTreeMap::new(),
            channels: None,
        }
    }
}

impl Accounts {
    fn shared(&mut self, platform: Platform) -> Shared {
        self.shared.entry(platform).or_default().clone()
    }

    pub fn is_preparing(&self, destination: u64) -> bool {
        self.preparing.contains_key(&destination)
    }

    pub fn preparing(&self) -> impl Iterator<Item = u64> {
        self.preparing.keys().copied()
    }

    pub fn stop_preparing(&mut self, destination: Option<u64>) {
        match destination {
            Some(id) => drop(self.preparing.remove(&id)),
            None => self.preparing.clear(),
        }
    }

    fn cancel_sign_in(&mut self) {
        if let Some(signing_in) = self.signing_in.take() {
            signing_in.is_cancelled.store(true, Ordering::Relaxed);
        }
    }
}

/// Saves the newest token, and tells the app if that fails.
fn keep(platform: Platform, sender: Sender<Answer>) -> Keep {
    Box::new(move |saved| {
        let saved = serde_json::to_string(saved).unwrap_or_default();
        if let Err(problem) = keys::save_secret(&account_name(platform), &saved) {
            // Without the app, nobody can read it.
            let _ = sender.send(Answer::NotKept(problem));
        }
    })
}

impl App {
    /// The registered app of the user, or the one of this build.
    fn client(&self, platform: Platform) -> Client {
        match self.preferences.client_ids.get(&platform) {
            Some(id) => Client {
                id: id.clone(),
                secret: keys::load_secret(&secret_name(platform)).unwrap_or_default(),
            },
            None => built_in(platform),
        }
    }

    pub fn set_client(&mut self, platform: Platform, id: &str, secret: &str) -> Outcome {
        self.sign_out(platform);
        keys::save_secret(&secret_name(platform), secret.trim())?;
        match id.trim() {
            "" => self.preferences.client_ids.remove(&platform),
            id => self.preferences.client_ids.insert(platform, id.into()),
        };
        self.save_preferences();
        Ok(())
    }

    pub fn sign_in(&mut self, platform: Platform) -> Outcome {
        let client = self.client(platform);
        if client.id.is_empty() {
            return Err(format!(
                "This version has no app at {name} yet. Enter the one that you registered at \
                 {name}, or use a stream key.",
                name = platform.name()
            ));
        }
        self.accounts.cancel_sign_in();
        let is_cancelled = Arc::new(AtomicBool::new(false));
        self.accounts.turn += 1;
        let turn = self.accounts.turn;
        self.accounts.signing_in = Some(SigningIn {
            platform,
            turn,
            prompt: None,
            is_cancelled: is_cancelled.clone(),
        });
        let sender = self.accounts.sender.clone();
        let servers = self.accounts.servers.clone();
        let shared = self.accounts.shared(platform);
        let leaving = self.accounts.leaving.remove(&platform);
        thread::spawn(move || {
            // It would delete the new token.
            if let Some(leaving) = leaving {
                let _ = leaving.join();
            }
            let show = |prompt| drop(sender.send(Answer::Prompt(turn, prompt)));
            let keep = keep(platform, sender.clone());
            let result = sign_in(platform, client, servers, keep, &is_cancelled, show);
            let result = result.map(|account| {
                let name = account.saved().name.clone();
                *shared.lock().unwrap_or_else(PoisonError::into_inner) = Some(account);
                name
            });
            let _ = sender.send(Answer::SignedIn(turn, platform, result));
        });
        Ok(())
    }

    pub fn cancel_sign_in(&mut self) {
        self.accounts.cancel_sign_in();
    }

    pub fn sign_out(&mut self, platform: Platform) {
        if self.preferences.accounts.contains_key(&platform) {
            let load = self.loader(platform);
            let shared = self.accounts.shared(platform);
            let leaving = thread::spawn(move || {
                let account = shared
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .take()
                    .or_else(load);
                let _ = keys::save_secret(&account_name(platform), "");
                if let Some(account) = account {
                    // Can take long without a connection.
                    thread::spawn(move || account.sign_out());
                }
            });
            self.accounts.leaving.insert(platform, leaving);
        }
        self.forget_account(platform);
    }

    fn forget_account(&mut self, platform: Platform) {
        self.preferences.accounts.remove(&platform);
        self.save_preferences();
        let accounts = &mut self.accounts;
        accounts.shared.remove(&platform);
        accounts.schedules.remove(&platform);
        accounts.sent.remove(&platform);
        if platform == Platform::Restream {
            accounts.channels = None;
        }
        let settings = &self.settings.destinations;
        accounts.picked.retain(|id, _| {
            let destination = settings.iter().find(|destination| destination.id == *id);
            destination.and_then(Destination::platform) != Some(platform)
        });
    }

    /// Opens the saved account, in a thread because the credential store can wait
    /// for the user.
    fn loader(&self, platform: Platform) -> impl FnOnce() -> Option<Account> + Send + 'static {
        let own_id = self.preferences.client_ids.get(&platform).cloned();
        let servers = self.accounts.servers.clone();
        let keep = keep(platform, self.accounts.sender.clone());
        move || {
            let saved = keys::load_secret(&account_name(platform))?;
            let saved = serde_json::from_str(&saved).ok()?;
            let client = match own_id {
                Some(id) => Client {
                    id,
                    secret: keys::load_secret(&secret_name(platform)).unwrap_or_default(),
                },
                None => built_in(platform),
            };
            Some(Account::new(platform, client, servers, saved, keep))
        }
    }

    /// Runs `work` with an account in a thread, and sends its answer.
    fn ask<T: 'static>(
        &mut self,
        platform: Platform,
        work: impl FnOnce(&mut Account) -> Result<T, Problem> + Send + 'static,
        answer: impl FnOnce(Result<T, Problem>) -> Answer + Send + 'static,
    ) {
        if !self.preferences.accounts.contains_key(&platform) {
            let _ = self
                .accounts
                .sender
                .send(answer(Err(Problem::SignedOut(platform))));
            return;
        }
        let load = self.loader(platform);
        let shared = self.accounts.shared(platform);
        let sender = self.accounts.sender.clone();
        thread::spawn(move || {
            // One at a time, because a token for a new one works only once.
            let mut account = shared.lock().unwrap_or_else(PoisonError::into_inner);
            if account.is_none() {
                *account = load();
            }
            let result = match &mut *account {
                Some(account) => work(account),
                None => Err(Problem::SignedOut(platform)),
            };
            drop(account);
            let _ = sender.send(answer(result));
        });
    }

    // Going live.

    /// Gets the server and the key from the account, and starts the stream when
    /// they are here.
    pub fn prepare_stream(&mut self, destination: u64, platform: Platform) {
        let Some(entry) = self
            .settings
            .destinations
            .iter()
            .find(|entry| entry.id == destination)
        else {
            return;
        };
        let layout = entry.layout;
        let scheduled = self.accounts.picked.get(&destination);
        let scheduled = scheduled.map(|entry| entry.id.clone());
        // Made for a stream that did not start or lost its connection.
        let unfinished = self.accounts.broadcasts.get(&destination).cloned();
        let details = self.preferences.details.clone();
        // YouTube gets them with a new broadcast.
        let sends = self.preferences.unsent.contains(&platform)
            && (platform != Platform::YouTube || scheduled.is_some());
        self.accounts.turn += 1;
        let turn = self.accounts.turn;
        self.accounts.preparing.insert(destination, turn);
        self.ask(
            platform,
            move |account| {
                let id = scheduled.as_deref();
                let mut ingest = match &unfinished {
                    // It can have ended meanwhile.
                    Some(unfinished) if id.is_none() => account
                        .ingest(layout, Some(unfinished), &details)
                        .or_else(|_| account.ingest(layout, None, &details))?,
                    _ => account.ingest(layout, id, &details)?,
                };
                // A wrong title is no reason to stay offline.
                if sends && let Err(problem) = account.send_details(&details, id) {
                    ingest.warning = Some(problem.to_string());
                }
                Ok(ingest)
            },
            move |result| Answer::Ingest {
                destination,
                turn,
                result,
            },
        );
    }

    fn start_prepared(&mut self, destination: u64, ingest: Ingest) -> Outcome {
        if let Some(broadcast) = ingest.broadcast {
            self.accounts.broadcasts.insert(destination, broadcast);
        }
        self.require_no_test()?;
        self.engine
            .start_stream_to(destination, &self.settings, &ingest.server, &ingest.key)
            .map_err(text)?;
        let entry = self.settings.destinations.iter();
        let platform = entry
            .filter(|entry| entry.id == destination)
            .find_map(Destination::platform);
        match (ingest.warning, platform) {
            (Some(warning), _) => {
                self.tell(
                    format!("The stream starts, but not everything worked. {warning}"),
                    true,
                );
            }
            (None, Some(platform)) if self.preferences.unsent.remove(&platform) => {
                self.save_preferences();
            }
            _ => {}
        }
        Ok(())
    }

    /// Forgets the scheduled and unfinished streams of channels that go to another
    /// platform with these settings, or nowhere.
    pub fn forget_moved_streams(&mut self, settings: &Settings) {
        let platform = |all: &[Destination], id| {
            let mut all = all.iter();
            all.find(|entry| entry.id == id)
                .and_then(Destination::platform)
        };
        let old = &self.settings.destinations;
        let stays = |id| platform(old, id) == platform(&settings.destinations, id);
        self.accounts.picked.retain(|&id, _| stays(id));
        self.accounts.broadcasts.retain(|&id, _| stays(id));
    }

    /// A stream has its connection. That YouTube takes it does not mean yet that
    /// viewers can see it (ORI-10).
    pub fn stream_runs(&mut self, destination: u64) {
        if let Some(broadcast) = self.accounts.broadcasts.get(&destination) {
            let delay = Duration::from_secs(self.settings.delay_seconds.into());
            let now = Instant::now();
            let hidden = Hidden {
                broadcast: broadcast.clone(),
                next: Some(now + delay + LOOK),
                looks: 0,
                until: now + delay + SHOWN,
            };
            self.accounts.hidden.insert(destination, hidden);
        }
    }

    /// The stream of a channel is not running any more.
    pub fn stream_stopped(&mut self, destination: u64) {
        self.accounts.hidden.remove(&destination);
    }

    pub fn look_at_broadcasts(&mut self) {
        let now = Instant::now();
        let due = |hidden: &Hidden| hidden.next.is_some_and(|next| next <= now);
        let hidden = self.accounts.hidden.iter_mut();
        let due: Vec<_> = hidden
            .filter(|(_, hidden)| due(hidden))
            .map(|(&destination, hidden)| {
                hidden.next = None;
                hidden.looks += 1;
                let start = hidden.looks >= STARTING_LOOK;
                (destination, hidden.broadcast.clone(), start)
            })
            .collect();
        for (destination, broadcast, start) in due {
            let id = broadcast.clone();
            self.ask(
                Platform::YouTube,
                move |account| account.is_live(&id, start),
                move |result| Answer::Shown(destination, broadcast, result),
            );
        }
    }

    fn keep_shown(&mut self, destination: u64, broadcast: &str, result: Result<bool, Problem>) {
        let hidden = self.accounts.hidden.get_mut(&destination);
        let Some(hidden) = hidden.filter(|hidden| hidden.broadcast == broadcast) else {
            return;
        };
        let is_shown = matches!(result, Ok(true));
        if !is_shown && Instant::now() < hidden.until {
            hidden.next = Some(Instant::now() + LOOK);
            return;
        }
        self.accounts.hidden.remove(&destination);
        let name = self.output_name(OutputId::Stream(destination));
        if is_shown {
            self.tell(
                format!("{name}: your stream is live on YouTube now."),
                false,
            );
        } else {
            let problem = self.problem(result.as_ref().err());
            let problem = problem.unwrap_or_else(|| "YouTube does not say why.".into());
            self.tell(
                format!(
                    "{name}: your stream is not live on YouTube yet. {problem} Look at the stream in YouTube \
                     Studio, or end it and go live again."
                ),
                true,
            );
        }
    }

    /// The user ended a stream, so its scheduled entry is over.
    pub fn stream_ended(&mut self, destination: u64) {
        self.accounts.broadcasts.remove(&destination);
        if self.accounts.picked.remove(&destination).is_some() {
            self.accounts.schedules.clear();
        }
    }

    // Schedules and details.

    pub fn load_upcoming(&mut self, platform: Platform) {
        let schedule = self.accounts.schedules.entry(platform).or_default();
        if schedule.is_loading {
            return;
        }
        schedule.is_loading = true;
        schedule.problem = None;
        self.ask(platform, Account::upcoming, move |result| {
            Answer::Upcoming(platform, result)
        });
    }

    /// Picks an entry of a schedule, and copies what it is about into the form.
    /// With Twitch it only does the latter (ACC-07). A channel that uses a stream
    /// key changes to the account, because a key cannot go to an entry. Without a
    /// channel, it adds one.
    pub fn pick_upcoming(
        &mut self,
        platform: Platform,
        id: &str,
        destination: Option<u64>,
    ) -> Outcome {
        let schedule = self.accounts.schedules.get(&platform);
        let mut entries = schedule
            .and_then(|schedule| schedule.entries.as_deref())
            .into_iter()
            .flatten();
        let entry = entries.find(|entry| entry.id == id).cloned();
        let entry = entry.ok_or("This stream is not in the list any more. Refresh it.")?;
        let destination = match platform {
            Platform::Twitch => None,
            _ => Some(self.use_account(platform, destination)?),
        };
        let mut details = self.preferences.details.clone();
        details.title.clone_from(&entry.title);
        if platform == Platform::Twitch {
            details.twitch_category.clone_from(&entry.category);
        } else {
            details.description.clone_from(&entry.description);
        }
        if platform == Platform::YouTube {
            details.youtube_category.clone_from(&entry.category);
        }
        if let Some(privacy) = entry.privacy {
            details.privacy = privacy;
        }
        self.save_details(details);
        if let Some(destination) = destination {
            // One event goes to one destination.
            self.accounts.picked.retain(|_, other| other.id != entry.id);
            self.accounts.picked.insert(destination, entry);
            // It has all of this already.
            self.preferences.unsent.remove(&platform);
            self.save_preferences();
        }
        Ok(())
    }

    pub fn use_account(&mut self, platform: Platform, channel: Option<u64>) -> Result<u64, String> {
        let mut settings = self.settings.clone();
        // Keys belong to the ID, also in other profiles.
        let new_id = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |time| time.as_millis() as u64);
        let id = settings
            .use_account(platform, channel, new_id)
            .ok_or("This channel is not in the settings any more.")?;
        if settings != self.settings {
            self.save_settings(settings, &[])?;
        }
        Ok(id)
    }

    pub fn unpick_upcoming(&mut self, destination: u64) {
        self.accounts.picked.remove(&destination);
    }

    pub fn save_details(&mut self, details: StreamDetails) {
        let details = details.checked();
        if self.preferences.details != details {
            self.preferences.details = details;
            self.preferences.unsent = BTreeSet::from(Platform::ALL);
            self.accounts.sent.clear();
            self.save_preferences();
        }
    }

    /// Sends the form to every account (ACC-06).
    pub fn send_details(&mut self) -> Outcome {
        let platforms: Vec<_> = self.preferences.accounts.keys().copied().collect();
        if platforms.is_empty() {
            return Err("Sign in to a platform in Settings first.".into());
        }
        for platform in platforms {
            let details = self.preferences.details.clone();
            let broadcasts = if platform == Platform::YouTube {
                let picked = self.accounts.picked.iter();
                let is_youtube = |id: &u64| {
                    let mut entries = self.settings.destinations.iter();
                    entries
                        .any(|entry| entry.id == *id && entry.platform() == Some(Platform::YouTube))
                };
                let picked = picked.filter(|(id, _)| is_youtube(id));
                let picked = picked.map(|(_, entry)| entry.id.clone());
                let live = self.accounts.broadcasts.values().cloned();
                let all: BTreeSet<_> = picked.chain(live).collect();
                all.into_iter().map(Some).collect()
            } else {
                vec![None]
            };
            // Nothing is there yet to change, and going live uses the form.
            if broadcasts.is_empty() {
                continue;
            }
            self.accounts.sent.insert(platform, Sent::Waiting);
            self.ask(
                platform,
                move |account| {
                    broadcasts
                        .iter()
                        .try_for_each(|id| account.send_details(&details, id.as_deref()))
                },
                move |result| Answer::Sent(platform, result),
            );
        }
        Ok(())
    }

    /// Schedules a stream on YouTube with the form.
    pub fn schedule_stream(&mut self, time: String) {
        self.accounts.is_scheduling = true;
        let details = self.preferences.details.clone();
        self.ask(
            Platform::YouTube,
            move |account| account.schedule(&details, &time),
            Answer::Scheduled,
        );
    }

    pub fn find_categories(&mut self, platform: Platform, words: String) {
        let asked = words.clone();
        self.ask(
            platform,
            move |account| account.find_categories(&words),
            move |result| Answer::Categories(platform, asked, result),
        );
    }

    pub fn load_channels(&mut self) {
        self.ask(Platform::Restream, Account::channels, Answer::Channels);
    }

    // Answers.

    /// Takes what the threads found. Returns whether there was something.
    pub fn keep_answers(&mut self) -> bool {
        let answers: Vec<_> = self.accounts.answers.try_iter().collect();
        let any = !answers.is_empty();
        for answer in answers {
            self.keep_answer(answer);
        }
        any
    }

    fn keep_answer(&mut self, answer: Answer) {
        match answer {
            Answer::Prompt(turn, prompt) => {
                if let Some(signing_in) = &mut self.accounts.signing_in
                    && signing_in.turn == turn
                {
                    signing_in.prompt = Some(prompt);
                }
            }
            Answer::SignedIn(turn, platform, result) => self.signed_in(turn, platform, result),
            Answer::NotKept(problem) => self.tell(problem, true),
            Answer::Upcoming(platform, result) => {
                let problem = self.problem(result.as_ref().err());
                let schedule = self.accounts.schedules.entry(platform).or_default();
                schedule.is_loading = false;
                schedule.problem = problem;
                if let Ok(entries) = result {
                    schedule.entries = Some(entries);
                }
            }
            Answer::Ingest {
                destination,
                turn,
                result,
            } => {
                // The user can have stopped it meanwhile.
                if self.accounts.preparing.get(&destination) != Some(&turn) {
                    // The next stream can use what it made.
                    if let Some(broadcast) = result.ok().and_then(|ingest| ingest.broadcast) {
                        let broadcasts = &mut self.accounts.broadcasts;
                        broadcasts.entry(destination).or_insert(broadcast);
                    }
                    return;
                }
                self.accounts.preparing.remove(&destination);
                let problem = self.problem(result.as_ref().err());
                let outcome = match result {
                    Ok(ingest) => self.start_prepared(destination, ingest),
                    Err(_) => Err(problem.unwrap_or_default()),
                };
                if let Err(problem) = outcome {
                    let name = self.output_name(OutputId::Stream(destination));
                    self.tell(format!("{name}: {problem}"), true);
                }
            }
            Answer::Shown(destination, broadcast, result) => {
                self.keep_shown(destination, &broadcast, result);
            }
            Answer::Sent(platform, result) => {
                let sent = match self.problem(result.as_ref().err()) {
                    Some(problem) => Sent::Problem(problem),
                    None => {
                        self.preferences.unsent.remove(&platform);
                        self.save_preferences();
                        Sent::Done
                    }
                };
                self.accounts.sent.insert(platform, sent);
            }
            Answer::Scheduled(result) => {
                self.accounts.is_scheduling = false;
                match self.problem(result.as_ref().err()) {
                    Some(problem) => self.tell(problem, true),
                    None => self.tell("The stream is scheduled on YouTube.", false),
                }
                // It can be there although its picture was refused.
                self.load_upcoming(Platform::YouTube);
            }
            Answer::Categories(platform, words, result) => {
                match self.problem(result.as_ref().err()) {
                    Some(problem) => self.tell(problem, true),
                    None => {
                        let found = result.unwrap_or_default();
                        self.accounts.categories.insert(platform, (words, found));
                    }
                }
            }
            Answer::Channels(result) => match self.problem(result.as_ref().err()) {
                Some(problem) => self.tell(problem, true),
                None => self.accounts.channels = result.ok(),
            },
        }
    }

    fn signed_in(&mut self, turn: u64, platform: Platform, result: Result<String, Problem>) {
        let is_current = self
            .accounts
            .signing_in
            .as_ref()
            .is_some_and(|signing_in| signing_in.turn == turn);
        if is_current {
            self.accounts.signing_in = None;
        }
        match result {
            Ok(name) => {
                self.preferences.accounts.insert(platform, name.clone());
                self.save_preferences();
                self.accounts.schedules.remove(&platform);
                self.tell(
                    format!("Signed in to {} as {name}.", platform.name()),
                    false,
                );
            }
            // The user knows, or has already started again.
            Err(problem) if is_current && problem != Problem::Cancelled => {
                self.tell(problem.to_string(), true);
            }
            Err(_) => {}
        }
    }

    /// The text of a problem. An account that has ended is signed out here as well.
    fn problem(&mut self, problem: Option<&Problem>) -> Option<String> {
        if let Some(Problem::SignedOut(platform)) = problem {
            self.forget_account(*platform);
        }
        problem.map(ToString::to_string)
    }

    pub fn finish_accounts(&mut self) {
        self.accounts.cancel_sign_in();
        self.accounts.stop_preparing(None);
    }

    // For the interface.

    pub fn account_values(&self) -> Vec<(&'static str, Value)> {
        let accounts = &self.accounts;
        let platforms = Platform::ALL.map(|platform| {
            let own = self.preferences.client_ids.get(&platform);
            let signing_in = accounts.signing_in.as_ref();
            let signing_in = signing_in.filter(|signing_in| signing_in.platform == platform);
            let prompt = signing_in.and_then(|signing_in| signing_in.prompt.as_ref());
            json!({
                "platform": platform,
                "label": platform.name(),
                "account": self.preferences.accounts.get(&platform),
                "isReady": own.is_some() || !built_in(platform).id.is_empty(),
                "clientId": own,
                "needsSecret": platform != Platform::Twitch,
                "isSigningIn": signing_in.is_some(),
                "address": prompt.map(|prompt| &prompt.address),
                "code": prompt.and_then(|prompt| prompt.code.as_ref()),
            })
        });
        let schedules: Map<_, _> = accounts
            .schedules
            .iter()
            .map(|(platform, schedule)| {
                let value = json!({
                    "isLoading": schedule.is_loading,
                    "problem": schedule.problem,
                    "entries": schedule.entries,
                });
                (platform.code().into(), value)
            })
            .collect();
        let sent: Map<_, _> = accounts
            .sent
            .iter()
            .map(|(platform, sent)| {
                let value = match sent {
                    Sent::Waiting => json!({"state": "waiting", "problem": null}),
                    Sent::Done => json!({"state": "done", "problem": null}),
                    Sent::Problem(problem) => json!({"state": "problem", "problem": problem}),
                };
                (platform.code().into(), value)
            })
            .collect();
        let categories: Map<_, _> = accounts
            .categories
            .iter()
            .map(|(platform, (words, found))| {
                let value = json!({"words": words, "found": found});
                (platform.code().into(), value)
            })
            .collect();
        vec![
            ("accounts", json!(platforms)),
            ("schedules", Value::Object(schedules)),
            ("picked", json!(accounts.picked)),
            ("details", json!(self.preferences.details)),
            ("sentDetails", Value::Object(sent)),
            ("isScheduling", json!(accounts.is_scheduling)),
            ("foundCategories", Value::Object(categories)),
            ("restreamChannels", json!(accounts.channels)),
        ]
    }
}
