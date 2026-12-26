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
    Account, Channel, Client, Ingest, Keep, Problem, Prompt, Servers, Showing, Upcoming, sign_in,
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
    /// What viewers get of a stream, with the broadcast that was asked for.
    Shown(u64, Option<String>, Result<Showing, Problem>),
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
    /// The streams that are looked at on their platform.
    watches: BTreeMap<u64, Watch>,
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

/// A stream that the app sends, as its platform shows it.
struct Watch {
    platform: Platform,
    /// The one on YouTube, or the one that Restream named.
    broadcast: Option<String>,
    /// When to look again. `None` while the answer is on its way.
    next: Option<Instant>,
    looks: u32,
    /// When the user hears that YouTube does not show it. `None` afterwards.
    until: Option<Instant>,
    was_live: bool,
    /// How many looks in a row found it ended or offline.
    gone: u32,
}

/// Between two looks at a stream that must start or has ended.
const LOOK: Duration = Duration::from_secs(5);
/// Between two looks at a stream that is live. The platforms limit how many an app
/// can have in a day.
const SLOW_LOOK: Duration = Duration::from_secs(30);
/// YouTube normally starts a broadcast alone within the looks before this one. The
/// app asks for it again after as many.
const STARTING_LOOK: u32 = 4;
/// So many looks come fast, until the stream is live.
const FIRST_LOOKS: u32 = 24;
/// Twitch and Kick can show a good stream as offline for a moment.
const OFFLINE_LOOKS: u32 = 6;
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
            watches: BTreeMap::new(),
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
        let settings = &self.settings;
        accounts.picked.retain(|&id, _| {
            let stream = settings.stream(id);
            stream.as_ref().and_then(Destination::platform) != Some(platform)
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
        let Some(entry) = self.settings.stream(destination) else {
            return;
        };
        let layout = entry.layout;
        let scheduled = self.accounts.picked.get(&self.picked_at(destination));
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
        let entry = self.settings.stream(destination);
        let platform = entry.as_ref().and_then(Destination::platform);
        match (ingest.warning, platform) {
            (Some(warning), _) => {
                let name = self.output_name(OutputId::Stream(destination));
                self.tell(
                    format!("{name}: the stream starts, but not everything worked. {warning}"),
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
        let platform = |all: &Settings, id| all.stream(id).and_then(|stream| stream.platform());
        let old = &self.settings;
        let stays = |id| platform(old, id) == platform(settings, id);
        self.accounts.picked.retain(|&id, _| stays(id));
        self.accounts.broadcasts.retain(|&id, _| stays(id));
    }

    /// A stream has its connection. That a platform takes it does not mean yet that
    /// viewers can see it, or that it does not end there (ORI-10, OUT-06).
    pub fn stream_runs(&mut self, destination: u64) {
        let stream = self.settings.stream(destination);
        let Some(platform) = stream.and_then(|stream| stream.platform()) else {
            return;
        };
        let broadcast = self.accounts.broadcasts.get(&destination).cloned();
        if platform == Platform::YouTube {
            let old = self.accounts.watches.get(&destination);
            let is_same = old.is_some_and(|watch| watch.broadcast == broadcast);
            // It connected again to the same broadcast.
            if broadcast.is_none() || is_same {
                return;
            }
        }
        let delay = Duration::from_secs(self.settings.delay_seconds.into());
        let now = Instant::now();
        let watch = Watch {
            platform,
            broadcast,
            next: Some(now + delay + LOOK),
            looks: 0,
            until: (platform == Platform::YouTube).then_some(now + delay + SHOWN),
            was_live: false,
            gone: 0,
        };
        self.accounts.watches.insert(destination, watch);
    }

    /// The stream of a channel is not running any more.
    pub fn stream_stopped(&mut self, destination: u64) {
        self.accounts.watches.remove(&destination);
    }

    pub fn look_at_streams(&mut self) {
        let now = Instant::now();
        let due = |watch: &Watch| watch.next.is_some_and(|next| next <= now);
        let watches = self.accounts.watches.iter_mut();
        let due: Vec<_> = watches
            .filter(|(_, watch)| due(watch))
            .map(|(&destination, watch)| {
                watch.next = None;
                watch.looks += 1;
                let start = watch.looks % STARTING_LOOK == 0;
                (destination, watch.platform, watch.broadcast.clone(), start)
            })
            .collect();
        for (destination, platform, broadcast, start) in due {
            let id = broadcast.clone();
            self.ask(
                platform,
                move |account| account.showing(id.as_deref(), start),
                move |result| Answer::Shown(destination, broadcast, result),
            );
        }
    }

    fn keep_shown(
        &mut self,
        destination: u64,
        broadcast: Option<&str>,
        result: Result<Showing, Problem>,
    ) {
        let watch = self.accounts.watches.get_mut(&destination);
        let Some(watch) = watch.filter(|watch| watch.broadcast.as_deref() == broadcast) else {
            return;
        };
        let platform = watch.platform;
        let now = Instant::now();
        // While the app connects again, the others show the stream as over, although
        // it can go on. What YouTube has ended stays so.
        let is_final = platform == Platform::YouTube && result == Ok(Showing::Ended);
        if self.lost.contains_key(&destination) && !is_final {
            watch.next = Some(now + LOOK);
            return;
        }
        let is_new = !watch.was_live;
        let mut wait = if is_new && watch.looks < FIRST_LOOKS {
            LOOK
        } else {
            SLOW_LOOK
        };
        watch.gone = match &result {
            Ok(Showing::Live(id)) => {
                watch.was_live = true;
                watch.until = None;
                watch.broadcast.clone_from(id);
                wait = SLOW_LOOK;
                0
            }
            Ok(Showing::Ended) => watch.gone + 1,
            Ok(Showing::Hidden) if watch.was_live => watch.gone + 1,
            // It says nothing about the stream.
            _ => watch.gone,
        };
        let gone = watch.gone;
        // One wrong answer must not end a good stream. Restream can also end its event
        // when the connection breaks, which the app may notice later.
        let needed = if platform == Platform::YouTube { 2 } else { 4 };
        let has_ended = result == Ok(Showing::Ended) && gone >= needed;
        if result == Ok(Showing::Ended) {
            wait = LOOK;
        }
        watch.next = Some(now + wait);
        let is_late = watch.until.is_some_and(|until| until < now);
        if is_late {
            watch.until = None;
        }

        let id = OutputId::Stream(destination);
        let name = self.output_name(id);
        let platform = platform.name();
        if let Err(Problem::SignedOut(_)) = &result {
            self.stream_stopped(destination);
            let problem = self.problem(result.as_ref().err()).unwrap_or_default();
            self.tell(format!("{name}: {problem} Your stream goes on."), true);
        } else if has_ended {
            self.stream_stopped(destination);
            self.stream_ended(destination);
            let reason = format!("It was ended on {platform}. To stream again, press Go Live.");
            self.engine.end(id, reason);
        } else if is_late && result != Ok(Showing::Ended) {
            let problem = self.problem(result.as_ref().err());
            let problem = problem.unwrap_or_else(|| "YouTube does not say why.".into());
            self.tell(
                format!(
                    "{name}: your stream is not live on YouTube yet. {problem} Look at the stream in \
                     YouTube Studio, or end it and go live again."
                ),
                true,
            );
        } else if gone == OFFLINE_LOOKS && result == Ok(Showing::Hidden) {
            // These platforms do not say whether they ended it, and are wrong at
            // times. The user decides.
            self.tell(
                format!(
                    "{name}: {platform} shows you as offline, although the app still sends your \
                     stream. Look at your channel. If viewers cannot see you, end the stream and go \
                     live again."
                ),
                true,
            );
        } else if is_new && matches!(result, Ok(Showing::Live(_))) {
            self.tell(
                format!("{name}: your stream is live on {platform} now."),
                false,
            );
        }
    }

    /// The stream that has the scheduled entry of this one. Restream takes both
    /// layouts for one entry, YouTube has one entry for each.
    fn picked_at(&self, destination: u64) -> u64 {
        let channel = self.settings.channel_of(destination);
        channel
            .filter(|channel| channel.platform() == Some(Platform::Restream))
            .map_or(destination, |channel| channel.id)
    }

    /// The user ended a stream, so its scheduled entry is over.
    pub fn stream_ended(&mut self, destination: u64) {
        self.accounts.broadcasts.remove(&destination);
        let picked_at = self.picked_at(destination);
        let shares = |id| matches!(id, OutputId::Stream(other) if other != destination && self.picked_at(other) == picked_at);
        // The other layout still goes to it.
        if self.is_running(shares) {
            return;
        }
        if self.accounts.picked.remove(&picked_at).is_some() {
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
            self.accounts
                .picked
                .insert(self.picked_at(destination), entry);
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
                let is_youtube = |id| {
                    let stream = self.settings.stream(id);
                    stream.and_then(|stream| stream.platform()) == Some(Platform::YouTube)
                };
                let picked = picked.filter(|&(&id, _)| is_youtube(id));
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
                    // A problem with one does not keep it from the others.
                    let send = |id: &Option<_>| account.send_details(&details, id.as_deref());
                    let results: Vec<_> = broadcasts.iter().map(send).collect();
                    results.into_iter().collect()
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
                self.keep_shown(destination, broadcast.as_deref(), result);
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
