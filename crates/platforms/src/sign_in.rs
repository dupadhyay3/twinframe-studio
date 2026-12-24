//! Signing in with the browser (ACC-01). The app never sees the password.
//!
//! Twitch shows a code in the browser, which needs no secret. The others send the
//! browser back to a page that this computer serves for a moment (RFC 8252).

use std::{
    io::{BufRead, BufReader, ErrorKind, Read, Write},
    net::{Ipv4Addr, Ipv6Addr, TcpListener, TcpStream},
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::{Duration, Instant},
};

use base64::{Engine, prelude::BASE64_URL_SAFE_NO_PAD};
use serde_json::Value;
use sha2::{Digest, Sha256};
use twinframe_core::Platform;
use ureq::http::Method;

use crate::{
    Account, Client, Keep, Problem, Prompt, Saved, Servers,
    account::Tokens,
    http::{self, Call, Send, escape, unescape},
};

/// The address that the apps at Google, Kick and Restream need. Kick and Restream
/// accept only the exact one.
pub const REDIRECT: &str = "http://localhost:47813/callback";
const PORT: u16 = 47813;
const LONGEST: Duration = Duration::from_secs(10 * 60);
const TWITCH_SCOPES: &str = "channel:read:stream_key channel:manage:broadcast";
const RESTREAM_SCOPES: &str = "profile.read stream.read channel.read channel.write";

/// Signs in. `show` gets what the user has to open, and `keep` saves the account
/// now and each time its token changes.
pub fn sign_in(
    platform: Platform,
    client: Client,
    servers: Servers,
    keep: Keep,
    is_cancelled: &AtomicBool,
    show: impl FnOnce(Prompt),
) -> Result<Account, Problem> {
    let wait = Wait {
        until: Instant::now() + LONGEST,
        is_cancelled,
    };
    let tokens = if platform == Platform::Twitch {
        with_code(&client, &servers, &wait, show)?
    } else {
        with_page(platform, &client, &servers, &wait, show)?
    };
    let refresh = tokens.refresh.clone();
    let saved = Saved {
        refresh: refresh.ok_or(Problem::Unknown(platform))?,
        id: String::new(),
        name: String::new(),
    };
    let mut account = Account::new(platform, client, servers, saved, keep);
    account.set_tokens(tokens);
    account.find_name()?;
    Ok(account)
}

struct Wait<'a> {
    until: Instant,
    is_cancelled: &'a AtomicBool,
}

impl Wait<'_> {
    fn check(&self) -> Result<(), Problem> {
        if self.is_cancelled.load(Ordering::Relaxed) {
            Err(Problem::Cancelled)
        } else if Instant::now() > self.until {
            Err(Problem::TooSlow)
        } else {
            Ok(())
        }
    }

    fn sleep(&self, time: Duration) -> Result<(), Problem> {
        let end = Instant::now() + time;
        while Instant::now() < end {
            self.check()?;
            thread::sleep(Duration::from_millis(100));
        }
        self.check()
    }
}

/// The device code flow of Twitch.
fn with_code(
    client: &Client,
    servers: &Servers,
    wait: &Wait,
    show: impl FnOnce(Prompt),
) -> Result<Tokens, Problem> {
    const PLATFORM: Platform = Platform::Twitch;
    let post = |page: &str, fields: &[(&str, &str)]| {
        let call = Call {
            method: Method::POST,
            address: servers.address(page),
            headers: Vec::new(),
            body: Send::Form(fields),
        };
        http::send(PLATFORM, call)
    };
    let answer = post(
        "https://id.twitch.tv/oauth2/device",
        &[("client_id", &client.id), ("scopes", TWITCH_SCOPES)],
    )?;
    if !answer.is_good() {
        return Err(answer.problem(PLATFORM));
    }
    let text = |name: &str| {
        let text = answer.json[name].as_str().map(str::to_owned);
        text.ok_or(Problem::Unknown(PLATFORM))
    };
    let device_code = text("device_code")?;
    show(Prompt {
        address: checked_page(text("verification_uri")?, servers, PLATFORM)?,
        code: Some(text("user_code")?),
    });
    let pause = Duration::from_secs(answer.json["interval"].as_u64().unwrap_or(5).clamp(1, 30));
    loop {
        wait.sleep(pause)?;
        let fields = [
            ("client_id", client.id.as_str()),
            ("scopes", TWITCH_SCOPES),
            ("device_code", &device_code),
            ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
        ];
        match post("https://id.twitch.tv/oauth2/token", &fields) {
            Ok(answer) if answer.is_good() => return Tokens::read(&answer.json, PLATFORM),
            Ok(answer) if answer.json["message"] == "authorization_pending" => {}
            Ok(answer) if answer.status >= 500 => {}
            Ok(_) => return Err(Problem::Declined(PLATFORM)),
            // The network can be away for a moment.
            Err(Problem::Unreachable(_)) => {}
            Err(problem) => return Err(problem),
        }
    }
}

/// Only a web page may open, whatever the answer says.
fn checked_page(page: String, servers: &Servers, platform: Platform) -> Result<String, Problem> {
    let is_web = page.starts_with("https://") || servers.stand_in.is_some();
    is_web.then_some(page).ok_or(Problem::Unknown(platform))
}

/// The browser comes back with a code to this computer.
fn with_page(
    platform: Platform,
    client: &Client,
    servers: &Servers,
    wait: &Wait,
    show: impl FnOnce(Prompt),
) -> Result<Tokens, Problem> {
    // A browser can use either address for `localhost`.
    let listeners: Vec<_> = [
        Some(TcpListener::bind((Ipv4Addr::LOCALHOST, PORT)).map_err(|_| Problem::PortInUse)?),
        TcpListener::bind((Ipv6Addr::LOCALHOST, PORT)).ok(),
    ]
    .into_iter()
    .flatten()
    .collect();
    for listener in &listeners {
        listener
            .set_nonblocking(true)
            .map_err(|_| Problem::PortInUse)?;
    }

    let state = random()?;
    let verifier = random()?;
    let challenge = BASE64_URL_SAFE_NO_PAD.encode(Sha256::digest(&verifier));
    let (page, scopes, more) = match platform {
        Platform::YouTube => (
            "https://accounts.google.com/o/oauth2/v2/auth",
            "https://www.googleapis.com/auth/youtube",
            // Without these, Google gives no token to keep.
            "&access_type=offline&prompt=consent",
        ),
        Platform::Kick => (
            "https://id.kick.com/oauth/authorize",
            "user:read channel:read channel:write streamkey:read",
            "",
        ),
        Platform::Restream => ("https://api.restream.io/login", RESTREAM_SCOPES, ""),
        Platform::Twitch => unreachable!("Twitch uses a code"),
    };
    let mut address = format!(
        "{}?response_type=code&client_id={}&redirect_uri={}&state={state}\
         &code_challenge={challenge}&code_challenge_method=S256{more}",
        servers.address(page),
        escape(&client.id),
        escape(REDIRECT),
    );
    if !scopes.is_empty() {
        address += &format!("&scope={}", escape(scopes));
    }
    show(Prompt {
        address,
        code: None,
    });

    let code = wait_for_browser(&listeners, &state, platform, wait)?;
    let token = match platform {
        Platform::YouTube => "https://oauth2.googleapis.com/token",
        Platform::Kick => "https://id.kick.com/oauth/token",
        _ => "https://api.restream.io/oauth/token",
    };
    let call = Call {
        method: Method::POST,
        address: servers.address(token),
        headers: Vec::new(),
        body: Send::Form(&[
            ("grant_type", "authorization_code"),
            ("code", &code),
            ("client_id", &client.id),
            ("client_secret", &client.secret),
            ("redirect_uri", REDIRECT),
            ("code_verifier", &verifier),
        ]),
    };
    let answer = http::send(platform, call)?;
    if !answer.is_good() {
        return Err(answer.problem(platform));
    }
    Tokens::read(&answer.json, platform)
}

fn wait_for_browser(
    listeners: &[TcpListener],
    state: &str,
    platform: Platform,
    wait: &Wait,
) -> Result<String, Problem> {
    loop {
        for listener in listeners {
            let stream = match listener.accept() {
                Ok((stream, _)) => stream,
                Err(error) if error.kind() == ErrorKind::WouldBlock => continue,
                Err(_) => continue,
            };
            // Browsers also ask for an icon, and open connections in advance.
            let Some(query) = read_query(&stream) else {
                continue;
            };
            let value = |name: &str| {
                let mut fields = query.split('&').filter_map(|field| field.split_once('='));
                let field = fields.find(|(field, _)| *field == name);
                field.map(|(_, value)| unescape(value))
            };
            // Another page could try to sign in with an account of its own.
            if value("state").as_deref() != Some(state) {
                answer(stream, "This page does not belong to TwinFrame Studio.");
                continue;
            }
            let code = value("code").filter(|code| !code.is_empty());
            answer(
                stream,
                if code.is_some() {
                    "You can close this page and go back to TwinFrame Studio."
                } else {
                    "Signing in was not allowed. You can close this page."
                },
            );
            return code.ok_or(Problem::Declined(platform));
        }
        wait.sleep(Duration::from_millis(100))?;
    }
}

/// What follows the `?` in a request for the page of [`REDIRECT`].
fn read_query(stream: &TcpStream) -> Option<String> {
    stream.set_nonblocking(false).ok()?;
    stream.set_read_timeout(Some(Duration::from_secs(2))).ok()?;
    let mut line = String::new();
    BufReader::new(stream.take(16 << 10))
        .read_line(&mut line)
        .ok()?;
    let page = line.strip_prefix("GET ")?.split(' ').next()?;
    page.strip_prefix("/callback?").map(str::to_owned)
}

fn answer(mut stream: TcpStream, text: &str) {
    let page = format!(
        "<!doctype html><meta charset=utf-8><title>TwinFrame Studio</title>\
         <body style=\"font:18px sans-serif;margin:15vh auto;max-width:30em;text-align:center\">\
         <p>{text}</p>"
    );
    // The user sees the result in the app as well.
    let _ = write!(
        stream,
        "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\n\
         Connection: close\r\n\r\n{page}",
        page.len()
    );
}

/// 256 random bits as text.
fn random() -> Result<String, Problem> {
    let mut bytes = [0; 32];
    getrandom::fill(&mut bytes)
        .map_err(|_| Problem::Invalid("This computer gave no random numbers."))?;
    Ok(BASE64_URL_SAFE_NO_PAD.encode(bytes))
}

impl Tokens {
    pub fn read(json: &Value, platform: Platform) -> Result<Self, Problem> {
        let text = |name: &str| json[name].as_str().map(str::to_owned);
        Ok(Self {
            access: text("access_token").ok_or(Problem::Unknown(platform))?,
            refresh: text("refresh_token"),
            // Used a little less long, so that no request comes too late.
            until: Instant::now()
                + Duration::from_secs(json["expires_in"].as_u64().unwrap_or(3600))
                    .saturating_sub(Duration::from_secs(60))
                    .min(Duration::from_secs(24 * 3600)),
        })
    }
}
