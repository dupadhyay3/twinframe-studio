use std::{fs, path::Path, time::Instant};

use base64::{Engine, prelude::BASE64_STANDARD};
use serde_json::Value;
use twinframe_core::{Category, Layout, Platform, Service, StreamDetails};
use ureq::http::Method;

use crate::{
    Channel, Client, Ingest, Problem, Saved, Servers, Showing, Upcoming,
    http::{self, Answer, Call, Send},
    kick, restream, twitch, youtube,
};

/// Saves an account in the credential store.
pub type Keep = Box<dyn Fn(&Saved) + std::marker::Send>;

/// A signed-in account. Use one at a time for each platform, because Twitch and
/// Kick accept each token for a new one only once.
pub struct Account {
    pub(crate) platform: Platform,
    client: Client,
    servers: Servers,
    saved: Saved,
    tokens: Option<Tokens>,
    keep: Keep,
}

pub(crate) struct Tokens {
    pub access: String,
    pub refresh: Option<String>,
    pub until: Instant,
}

impl Account {
    pub fn new(
        platform: Platform,
        client: Client,
        servers: Servers,
        saved: Saved,
        keep: Keep,
    ) -> Self {
        Self {
            platform,
            client,
            servers,
            saved,
            tokens: None,
            keep,
        }
    }

    pub fn saved(&self) -> &Saved {
        &self.saved
    }

    pub(crate) fn id(&self) -> &str {
        &self.saved.id
    }

    pub(crate) fn server(&self, service: Service) -> Option<String> {
        self.servers.ingest(service)
    }

    pub(crate) fn set_tokens(&mut self, tokens: Tokens) {
        self.tokens = Some(tokens);
    }

    /// Asks for the name of the channel, and saves the account.
    pub(crate) fn find_name(&mut self) -> Result<(), Problem> {
        let (id, name) = match self.platform {
            Platform::Twitch => twitch::name(self)?,
            Platform::YouTube => youtube::name(self)?,
            Platform::Kick => kick::name(self)?,
            Platform::Restream => restream::name(self)?,
        };
        self.saved.id = id;
        self.saved.name = name;
        (self.keep)(&self.saved);
        Ok(())
    }

    /// Gets what a stream needs, just before it starts. `scheduled` is the entry of
    /// the schedule that the user picked.
    pub fn ingest(
        &mut self,
        layout: Layout,
        scheduled: Option<&str>,
        details: &StreamDetails,
    ) -> Result<Ingest, Problem> {
        match self.platform {
            Platform::Twitch => twitch::ingest(self),
            Platform::YouTube => youtube::ingest(self, layout, scheduled, details),
            Platform::Kick => kick::ingest(self),
            Platform::Restream => restream::ingest(self, scheduled),
        }
    }

    /// Whether viewers can see what the app sends. With `start`, this asks YouTube to
    /// show it. `broadcast` is the one on YouTube, or the one that Restream named.
    pub fn showing(&mut self, broadcast: Option<&str>, start: bool) -> Result<Showing, Problem> {
        match self.platform {
            Platform::Twitch => twitch::showing(self),
            Platform::YouTube => match broadcast {
                Some(id) => youtube::showing(self, id, start),
                None => Ok(Showing::Hidden),
            },
            Platform::Kick => kick::showing(self),
            Platform::Restream => restream::showing(self, broadcast),
        }
    }

    /// The upcoming streams, the next one first (ACC-05, ACC-07).
    pub fn upcoming(&mut self) -> Result<Vec<Upcoming>, Problem> {
        let mut upcoming = match self.platform {
            Platform::Twitch => twitch::upcoming(self)?,
            Platform::YouTube => youtube::upcoming(self)?,
            Platform::Restream => restream::upcoming(self)?,
            // Kick offers no list.
            Platform::Kick => Vec::new(),
        };
        // Those without a time are last.
        upcoming.sort_by_key(|entry| (entry.time.is_none(), entry.time.clone()));
        Ok(upcoming)
    }

    /// Sends the fields that this platform knows (ACC-06). `broadcast` is the one on
    /// YouTube that they belong to.
    pub fn send_details(
        &mut self,
        details: &StreamDetails,
        broadcast: Option<&str>,
    ) -> Result<(), Problem> {
        match self.platform {
            Platform::Twitch => twitch::send_details(self, details),
            Platform::YouTube => youtube::send_details(self, details, broadcast),
            Platform::Kick => kick::send_details(self, details),
            Platform::Restream => restream::send_details(self, details),
        }
    }

    /// Schedules a stream on YouTube. `time` is like `2026-12-24T18:00:00Z`.
    pub fn schedule(&mut self, details: &StreamDetails, time: &str) -> Result<(), Problem> {
        match self.platform {
            Platform::YouTube => youtube::schedule(self, details, time),
            _ => Err(Problem::Invalid("Only YouTube can schedule from here.")),
        }
    }

    /// All of them for YouTube, which has only a few.
    pub fn find_categories(&mut self, text: &str) -> Result<Vec<Category>, Problem> {
        match self.platform {
            Platform::Twitch => twitch::find_categories(self, text),
            Platform::Kick => kick::find_categories(self, text),
            Platform::YouTube => youtube::categories(self),
            Platform::Restream => Ok(Vec::new()),
        }
    }

    /// The channels that Restream streams to, with their own titles.
    pub fn channels(&mut self) -> Result<Vec<Channel>, Problem> {
        match self.platform {
            Platform::Restream => restream::channels(self),
            _ => Ok(Vec::new()),
        }
    }

    /// Tells the platform to forget the account. The app forgets it anyway.
    pub fn sign_out(self) {
        let token = self.saved.refresh.as_str();
        let (page, fields) = match self.platform {
            Platform::Twitch => (
                "https://id.twitch.tv/oauth2/revoke",
                vec![("client_id", self.client.id.as_str()), ("token", token)],
            ),
            Platform::YouTube => (
                "https://oauth2.googleapis.com/revoke",
                vec![("token", token)],
            ),
            Platform::Kick => (
                "https://id.kick.com/oauth/revoke",
                vec![("token", token), ("token_hint_type", "refresh_token")],
            ),
            Platform::Restream => (
                "https://api.restream.io/oauth/revoke",
                vec![("token", token), ("token_type_hint", "refresh_token")],
            ),
        };
        let user = format!("{}:{}", self.client.id, self.client.secret);
        let headers = match self.platform {
            Platform::Kick | Platform::Restream => vec![(
                "Authorization",
                format!("Basic {}", BASE64_STANDARD.encode(user)),
            )],
            _ => Vec::new(),
        };
        let call = Call {
            method: Method::POST,
            address: self.servers.address(page),
            headers,
            body: Send::Form(&fields),
        };
        let _ = http::send(self.platform, call);
    }

    // Requests with the account.

    pub(crate) fn get(&mut self, page: &str) -> Result<Value, Problem> {
        let answer = self.ask(Method::GET, page, &Json::Nothing)?;
        self.good(answer)
    }

    pub(crate) fn send(
        &mut self,
        method: Method,
        page: &str,
        body: Value,
    ) -> Result<Value, Problem> {
        let answer = self.ask(method, page, &Json::Value(body))?;
        self.good(answer)
    }

    /// Sends a picture.
    pub(crate) fn upload(&mut self, page: &str, file: &Path) -> Result<Value, Problem> {
        const TYPE: Problem = Problem::Invalid("Choose a thumbnail in JPG or PNG format.");
        let extension = file.extension().and_then(|extension| extension.to_str());
        let kind = match extension.map(str::to_ascii_lowercase).as_deref() {
            Some("jpg" | "jpeg") => "image/jpeg",
            Some("png") => "image/png",
            _ => return Err(TYPE),
        };
        let bytes = fs::read(file)
            .map_err(|_| Problem::Invalid("The thumbnail of the stream cannot be opened."))?;
        if bytes.len() > 2 << 20 {
            return Err(Problem::Invalid(
                "The thumbnail of the stream is larger than 2 MB. Choose a smaller one.",
            ));
        }
        let answer = self.ask(Method::POST, page, &Json::File(kind, &bytes))?;
        self.good(answer)
    }

    pub(crate) fn good(&self, answer: Answer) -> Result<Value, Problem> {
        if answer.is_good() {
            Ok(answer.json)
        } else {
            Err(answer.problem(self.platform))
        }
    }

    /// Any answer, so that the caller can tell them apart.
    pub(crate) fn ask(
        &mut self,
        method: Method,
        page: &str,
        body: &Json,
    ) -> Result<Answer, Problem> {
        if self
            .tokens
            .as_ref()
            .is_none_or(|tokens| tokens.until <= Instant::now())
        {
            self.renew()?;
        }
        let answer = self.ask_once(&method, page, body)?;
        if answer.status != 401 {
            return Ok(answer);
        }
        // The platform can end a token early.
        self.renew()?;
        let answer = self.ask_once(&method, page, body)?;
        if answer.status == 401 {
            return Err(Problem::SignedOut(self.platform));
        }
        Ok(answer)
    }

    fn ask_once(&self, method: &Method, page: &str, body: &Json) -> Result<Answer, Problem> {
        let tokens = self.tokens.as_ref();
        let tokens = tokens.ok_or(Problem::SignedOut(self.platform))?;
        let mut headers = vec![
            ("Authorization", format!("Bearer {}", tokens.access)),
            ("Accept", "application/json".into()),
        ];
        if self.platform == Platform::Twitch {
            headers.push(("Client-Id", self.client.id.clone()));
        }
        let body = match body {
            Json::Nothing => Send::Nothing,
            Json::Value(value) => Send::Json(value.clone()),
            Json::File(kind, bytes) => {
                headers.push(("Content-Type", (*kind).into()));
                Send::File(bytes)
            }
        };
        let call = Call {
            method: method.clone(),
            address: self.servers.address(page),
            headers,
            body,
        };
        http::send(self.platform, call)
    }

    /// Gets a new token with the saved one.
    fn renew(&mut self) -> Result<(), Problem> {
        let page = match self.platform {
            Platform::Twitch => "https://id.twitch.tv/oauth2/token",
            Platform::YouTube => "https://oauth2.googleapis.com/token",
            Platform::Kick => "https://id.kick.com/oauth/token",
            Platform::Restream => "https://api.restream.io/oauth/token",
        };
        let mut fields = vec![
            ("grant_type", "refresh_token"),
            ("refresh_token", self.saved.refresh.as_str()),
            ("client_id", self.client.id.as_str()),
        ];
        if !self.client.secret.is_empty() {
            fields.push(("client_secret", self.client.secret.as_str()));
        }
        let call = Call {
            method: Method::POST,
            address: self.servers.address(page),
            headers: Vec::new(),
            body: Send::Form(&fields),
        };
        let answer = http::send(self.platform, call)?;
        self.tokens = None;
        if matches!(answer.status, 400 | 401 | 403) {
            return Err(Problem::SignedOut(self.platform));
        }
        let json = self.good(answer)?;
        let tokens = Tokens::read(&json, self.platform)?;
        if let Some(refresh) = &tokens.refresh
            && *refresh != self.saved.refresh
        {
            self.saved.refresh.clone_from(refresh);
            (self.keep)(&self.saved);
        }
        self.tokens = Some(tokens);
        Ok(())
    }
}

pub(crate) enum Json<'a> {
    Nothing,
    Value(Value),
    File(&'static str, &'a [u8]),
}

/// A number or a text as text.
pub(crate) fn text(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        _ => None,
    }
}
