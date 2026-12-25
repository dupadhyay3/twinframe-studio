//! Requests with short time limits, whose errors never contain what was sent.

use std::{sync::OnceLock, time::Duration};

use serde_json::Value;
use twinframe_core::Platform;
use ureq::{
    Agent, Body,
    http::{Method, Request, Response},
    tls::{RootCerts, TlsConfig, TlsProvider},
};

use crate::{Problem, youtube};

/// More than any answer that this app needs.
const LARGEST: u64 = 4 << 20;

/// What to send. Parts of an address must be escaped with [`escape`].
pub struct Call<'a> {
    pub method: Method,
    pub address: String,
    pub headers: Vec<(&'static str, String)>,
    pub body: Send<'a>,
}

pub enum Send<'a> {
    Nothing,
    Json(Value),
    Form(&'a [(&'a str, &'a str)]),
    File(&'a [u8]),
}

pub struct Answer {
    pub status: u16,
    pub json: Value,
}

impl Answer {
    pub fn is_good(&self) -> bool {
        (200..300).contains(&self.status)
    }

    /// What the platform says is wrong, short enough for a message.
    pub fn problem(&self, platform: Platform) -> Problem {
        let error = &self.json["error"];
        if platform == Platform::YouTube
            && let Some(reason) = error["errors"][0]["reason"].as_str()
            && let Some(advice) = youtube::advice(reason)
        {
            return Problem::Invalid(advice);
        }
        // Google and Restream have an object, Twitch and Kick a text beside it.
        let texts = [
            &error["message"],
            &self.json["message"],
            &self.json["error_description"],
            error,
        ];
        let text = texts.iter().find_map(|text| text.as_str());
        match text.map(str::trim).filter(|text| !text.is_empty()) {
            Some(text) => Problem::Refused(platform, text.chars().take(200).collect()),
            None => Problem::Refused(platform, format!("error {}", self.status)),
        }
    }
}

fn agent() -> &'static Agent {
    static AGENT: OnceLock<Agent> = OnceLock::new();
    AGENT.get_or_init(|| {
        let tls = TlsConfig::builder()
            .provider(TlsProvider::NativeTls)
            .root_certs(RootCerts::PlatformVerifier)
            .build();
        Agent::config_builder()
            .tls_config(tls)
            .timeout_global(Some(Duration::from_secs(30)))
            .timeout_connect(Some(Duration::from_secs(10)))
            // A token must not follow to another server.
            .max_redirects(0)
            .http_status_as_error(false)
            .user_agent(concat!("TwinFrameStudio/", env!("CARGO_PKG_VERSION")))
            .build()
            .into()
    })
}

pub fn send(platform: Platform, call: Call) -> Result<Answer, Problem> {
    let mut request = Request::builder().method(call.method).uri(call.address);
    for (name, value) in call.headers {
        request = request.header(name, value);
    }
    let unknown = |_| Problem::Unknown(platform);
    let answer = match call.body {
        Send::Nothing => agent().run(request.body(()).map_err(unknown)?),
        Send::Json(value) => {
            let request = request.header("Content-Type", "application/json");
            agent().run(request.body(value.to_string()).map_err(unknown)?)
        }
        Send::Form(fields) => {
            let fields: Vec<_> = fields
                .iter()
                .map(|(name, value)| format!("{name}={}", escape(value)))
                .collect();
            let request = request.header("Content-Type", "application/x-www-form-urlencoded");
            agent().run(request.body(fields.join("&")).map_err(unknown)?)
        }
        Send::File(bytes) => agent().run(request.body(bytes).map_err(unknown)?),
    };
    read(
        answer.map_err(|_| Problem::Unreachable(platform))?,
        platform,
    )
}

fn read(mut answer: Response<Body>, platform: Platform) -> Result<Answer, Problem> {
    let text = answer
        .body_mut()
        .with_config()
        .limit(LARGEST)
        .read_to_vec()
        .map_err(|_| Problem::Unreachable(platform))?;
    Ok(Answer {
        status: answer.status().as_u16(),
        // Some answers are empty, or pages about a problem.
        json: serde_json::from_slice(&text).unwrap_or(Value::Null),
    })
}

/// For a part of an address or a form.
pub fn escape(text: &str) -> String {
    text.bytes().fold(String::new(), |mut escaped, byte| {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            escaped.push(char::from(byte));
        } else {
            escaped.push_str(&format!("%{byte:02X}"));
        }
        escaped
    })
}

/// The opposite of [`escape`], for the answer of the browser.
pub fn unescape(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut plain = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        let code = bytes
            .get(index + 1..index + 3)
            .filter(|_| bytes[index] == b'%')
            .and_then(|code| std::str::from_utf8(code).ok())
            .and_then(|code| u8::from_str_radix(code, 16).ok());
        plain.push(match (code, bytes[index]) {
            (Some(code), _) => code,
            (None, b'+') => b' ',
            (None, byte) => byte,
        });
        index += if code.is_some() { 3 } else { 1 };
    }
    String::from_utf8_lossy(&plain).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_and_back() {
        let text = "a b&c=d/ü%2";
        assert_eq!(escape(text), "a%20b%26c%3Dd%2F%C3%BC%252");
        assert_eq!(unescape(&escape(text)), text);
        assert_eq!(unescape("a+b%"), "a b%");
        assert_eq!(unescape("%é"), "%é");
    }
}
