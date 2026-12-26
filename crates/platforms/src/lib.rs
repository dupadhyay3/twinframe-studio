//! The accounts of streaming platforms (ACC-01 to ACC-07): signing in with the
//! browser, stream keys, upcoming streams and stream details.
//!
//! Every call waits for the network, so it belongs in a thread of its own.
//! Nothing here is ever logged, and no error contains a token or a key.

mod account;
mod http;
mod kick;
mod restream;
mod sign_in;
mod time;
mod twitch;
mod youtube;

pub use account::{Account, Keep};
pub use sign_in::{REDIRECT, sign_in};

use std::fmt;

use serde::{Deserialize, Serialize};
use twinframe_core::{Category, Platform, Privacy, Service};

/// What a platform gave to the developer of the app. The secret is empty where
/// none is needed.
#[derive(Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Client {
    pub id: String,
    pub secret: String,
}

/// What is kept in the credential store.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Saved {
    pub refresh: String,
    /// The number of the user or channel at the platform.
    pub id: String,
    pub name: String,
}

/// Where the platforms are. Tests use a server on this computer instead.
#[derive(Debug, Clone, Default)]
pub struct Servers {
    stand_in: Option<String>,
}

impl Servers {
    /// Uses one server on this computer for all platforms. `None` for any other
    /// address, because the server gets the tokens.
    pub fn stand_in(address: &str) -> Option<Self> {
        let port = address.strip_prefix("http://127.0.0.1:")?;
        port.parse::<u16>().ok()?;
        Some(Self {
            stand_in: Some(address.into()),
        })
    }

    /// The address of a page, such as `https://api.kick.com/public/v1/users`. The
    /// stand-in has it at `/api.kick.com/public/v1/users`.
    fn address(&self, page: &str) -> String {
        match (&self.stand_in, page.strip_prefix("https://")) {
            (Some(server), Some(page)) => format!("{server}/{page}"),
            _ => page.into(),
        }
    }

    /// Where the streams of a service go.
    fn ingest(&self, service: Service) -> Option<String> {
        if self.stand_in.is_some() {
            return Some("rtmp://127.0.0.1:19360/live".into());
        }
        service.server().map(str::to_owned)
    }
}

/// What the user has to do to sign in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Prompt {
    /// To open in the browser.
    pub address: String,
    /// To compare with the one in the browser, if there is one.
    pub code: Option<String>,
}

/// Where a stream goes. The key is secret.
#[derive(Clone, PartialEq, Eq)]
pub struct Ingest {
    pub server: String,
    pub key: String,
    /// The broadcast on YouTube.
    pub broadcast: Option<String>,
    /// What did not work, although the stream can start.
    pub warning: Option<String>,
}

/// What viewers get of a stream that the app sends.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Showing {
    /// Nothing, or nothing yet.
    Hidden,
    /// The stream, with its broadcast if the platform has them.
    Live(Option<String>),
    /// The platform ended the broadcast, whatever the app still sends.
    Ended,
}

/// An entry of a schedule (ACC-05, ACC-07).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Upcoming {
    pub id: String,
    pub title: String,
    pub description: String,
    /// As in `2026-12-24T18:00:00Z`.
    pub time: Option<String>,
    /// The address of the picture.
    pub picture: Option<String>,
    pub category: Option<Category>,
    /// Only on YouTube.
    pub privacy: Option<Privacy>,
}

/// A channel that Restream streams to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Channel {
    pub id: u64,
    pub name: String,
    pub title: String,
    /// `None` when the platform has none.
    pub description: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    /// No answer, or no network.
    Unreachable(Platform),
    /// The platform does not accept the saved account any more.
    SignedOut(Platform),
    /// What the platform says.
    Refused(Platform, String),
    /// An answer that this version does not know.
    Unknown(Platform),
    /// Another program uses the port for the answer of the browser.
    PortInUse,
    Cancelled,
    TooSlow,
    Declined(Platform),
    /// Something is not right before anything is sent.
    Invalid(&'static str),
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unreachable(platform) => write!(
                f,
                "{} does not answer. Check your internet connection.",
                platform.name()
            ),
            Self::SignedOut(platform) => write!(
                f,
                "Sign in to {} again, in Settings under Where to stream.",
                platform.name()
            ),
            Self::Refused(platform, reason) => write!(f, "{}: {reason}", platform.name()),
            Self::Unknown(platform) => write!(
                f,
                "{} gave an answer that this version does not understand.",
                platform.name()
            ),
            Self::PortInUse => f.write_str(
                "Another program uses the connection that signing in needs. Close other \
                 streaming programs and try again.",
            ),
            Self::Cancelled => f.write_str("Signing in was cancelled."),
            Self::TooSlow => f.write_str("Signing in took too long. Try again."),
            Self::Declined(platform) => {
                write!(f, "{} did not allow the app to sign in.", platform.name())
            }
            Self::Invalid(reason) => f.write_str(reason),
        }
    }
}

impl std::error::Error for Problem {}
