//! Stands in for the platforms on this computer, with the formats of their
//! documentation. It accepts only what the real ones accept.

// Each user needs only a part of this.
#![allow(dead_code)]

use std::{
    collections::{BTreeMap, BTreeSet},
    io::{BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream},
    sync::{Arc, Mutex},
    thread,
};

use serde_json::{Value, json};

#[derive(Clone)]
pub struct StandIn {
    pub address: String,
    state: Arc<Mutex<State>>,
}

#[derive(Default)]
struct State {
    /// The method, the page and the body of each request.
    log: Vec<(String, String, Value)>,
    count: u32,
    /// Each works once, as with Twitch and Kick.
    refresh: BTreeSet<String>,
    access: BTreeSet<String>,
    /// The state and the redirect of a page that asks to sign in.
    device_asked: u32,
    broadcasts: BTreeMap<String, Value>,
    is_silent: bool,
    /// Whether Twitch, Kick and Restream have a stream.
    is_on_air: bool,
    is_not_allowed: bool,
    streams: Vec<Value>,
}

impl StandIn {
    pub fn start(port: u16) -> Self {
        let listener = TcpListener::bind(("127.0.0.1", port)).unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let mut state = State::default();
        for (id, title, time) in [
            ("later", "Second show", "2030-02-01T18:00:00Z"),
            ("soon", "First show", "2030-01-01T18:00:00Z"),
        ] {
            state.broadcasts.insert(
                id.into(),
                json!({
                    "id": id,
                    "snippet": {
                        "title": title, "description": "About it",
                        "scheduledStartTime": time, "categoryId": "20",
                        "thumbnails": {"medium": {"url": format!("{address}/picture.bmp")}},
                    },
                    "status": {"privacyStatus": "private"},
                    "contentDetails": {
                        "enableAutoStart": false, "enableAutoStop": true, "enableDvr": false,
                    },
                }),
            );
        }
        let server = Self {
            address,
            state: Arc::new(Mutex::new(state)),
        };
        let shared = server.clone();
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let server = shared.clone();
                thread::spawn(move || server.serve(stream));
            }
        });
        server
    }

    /// The requests so far whose page has this in it.
    pub fn sent(&self, page: &str) -> Vec<(String, Value)> {
        let state = self.state.lock().unwrap();
        let requests = state.log.iter().filter(|(_, sent, _)| sent.contains(page));
        requests
            .map(|(method, _, body)| (method.clone(), body.clone()))
            .collect()
    }

    /// Whether YouTube gets no video.
    pub fn set_silent(&self, is_silent: bool) {
        self.state.lock().unwrap().is_silent = is_silent;
    }

    /// Whether Twitch, Kick and Restream have a stream.
    pub fn set_on_air(&self, is_on_air: bool) {
        self.state.lock().unwrap().is_on_air = is_on_air;
    }

    /// Ends every stream, as on the websites. The pages
    /// `stand-in/start` and `stand-in/end` do these too.
    pub fn end_streams(&self) {
        self.state.lock().unwrap().end_streams();
    }

    /// As for a channel that never turned on live streaming.
    pub fn forbid_streaming(&self) {
        self.state.lock().unwrap().is_not_allowed = true;
    }

    /// Ends every access token, as a platform can at any time.
    pub fn end_tokens(&self) {
        self.state.lock().unwrap().access.clear();
    }

    /// Ends the accounts, as when the user removes the app at the platform.
    pub fn end_accounts(&self) {
        let mut state = self.state.lock().unwrap();
        state.access.clear();
        state.refresh.clear();
    }

    fn serve(&self, mut stream: TcpStream) {
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let mut line = String::new();
        if reader.read_line(&mut line).is_err() {
            return;
        }
        let mut parts = line.split(' ');
        let (method, page) = (
            parts.next().unwrap_or("").to_owned(),
            parts.next().unwrap_or("").to_owned(),
        );
        let mut headers = BTreeMap::new();
        loop {
            let mut line = String::new();
            if reader.read_line(&mut line).is_err() || line.trim().is_empty() {
                break;
            }
            if let Some((name, value)) = line.split_once(':') {
                headers.insert(name.to_lowercase(), value.trim().to_owned());
            }
        }
        let length = headers.get("content-length");
        let length = length.and_then(|length| length.parse().ok()).unwrap_or(0);
        let mut body = vec![0; length];
        if reader.read_exact(&mut body).is_err() {
            return;
        }
        let kind = headers.get("content-type").cloned().unwrap_or_default();
        let body = if kind.contains("json") {
            serde_json::from_slice(&body).unwrap()
        } else if kind.contains("form") {
            form(&String::from_utf8(body).unwrap())
        } else {
            json!({"type": kind, "bytes": body.len()})
        };
        let token = headers.get("authorization").cloned().unwrap_or_default();
        let token = token.strip_prefix("Bearer ").unwrap_or("").to_owned();

        if page.contains("/picture.bmp") {
            // A green BMP of 16x9.
            let mut picture = vec![0; 54 + 16 * 9 * 3];
            picture[..2].copy_from_slice(b"BM");
            for (place, value) in [(10, 54), (14, 40), (18, 16), (22, 9), (26, 1), (28, 24)] {
                picture[place] = value;
            }
            for point in picture[54..].chunks_mut(3) {
                point.copy_from_slice(&[0x77, 0xaa, 0x33]);
            }
            let _ = write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: image/bmp\r\nContent-Length: {}\r\n\
                 Connection: close\r\n\r\n",
                picture.len()
            );
            let _ = stream.write_all(&picture);
            return;
        }
        let mut state = self.state.lock().unwrap();
        state.log.push((method.clone(), page.clone(), body.clone()));
        let (status, answer) = state.answer(&method, &page, &body, &token);
        drop(state);
        let (more, answer) = match answer {
            // The browser goes back to the app at once.
            Value::String(address) => (format!("Location: {address}\r\n"), String::new()),
            Value::Null => (String::new(), String::new()),
            answer => (String::new(), answer.to_string()),
        };
        let _ = write!(
            stream,
            "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\n{more}\
             Content-Length: {}\r\nConnection: close\r\n\r\n{answer}",
            answer.len()
        );
    }
}

fn form(text: &str) -> Value {
    let fields = text.split('&').filter_map(|field| field.split_once('='));
    let fields = fields.map(|(name, value)| (name.to_owned(), Value::from(plain(value))));
    Value::Object(fields.collect())
}

fn plain(text: &str) -> String {
    let mut bytes = text.bytes();
    let mut plain = Vec::new();
    while let Some(byte) = bytes.next() {
        plain.push(if byte == b'%' {
            let code = [bytes.next().unwrap(), bytes.next().unwrap()];
            u8::from_str_radix(std::str::from_utf8(&code).unwrap(), 16).unwrap()
        } else {
            byte
        });
    }
    String::from_utf8(plain).unwrap()
}

impl State {
    fn end_streams(&mut self) {
        self.is_on_air = false;
        for broadcast in self.broadcasts.values_mut() {
            broadcast["status"]["lifeCycleStatus"] = "complete".into();
        }
    }

    fn tokens(&mut self) -> (u16, Value) {
        self.count += 1;
        let (access, refresh) = (
            format!("access-{}", self.count),
            format!("refresh-{}", self.count),
        );
        self.access.insert(access.clone());
        self.refresh.insert(refresh.clone());
        (
            200,
            json!({
                "access_token": access, "refresh_token": refresh,
                "expires_in": 3600, "token_type": "bearer",
            }),
        )
    }

    fn answer(&mut self, method: &str, page: &str, body: &Value, token: &str) -> (u16, Value) {
        let (path, query) = page.split_once('?').unwrap_or((page, ""));
        let query = form(query);
        let refused = |text: &str| (400, json!({"error": {"message": text}, "message": text}));
        let path = path.trim_start_matches('/');

        // Signing in, without a token.
        match path {
            "stand-in/start" => {
                self.is_on_air = true;
                return (200, json!({}));
            }
            "stand-in/end" => {
                self.end_streams();
                return (200, json!({}));
            }
            "id.twitch.tv/oauth2/device" => {
                return (
                    200,
                    json!({
                        "device_code": "device", "user_code": "ABCDEFGH", "interval": 1,
                        "expires_in": 1800, "verification_uri": "http://127.0.0.1/activate",
                    }),
                );
            }
            "accounts.google.com/o/oauth2/v2/auth"
            | "id.kick.com/oauth/authorize"
            | "api.restream.io/login" => {
                assert_eq!(query["response_type"], "code");
                if path == "api.restream.io/login" {
                    assert_eq!(
                        query["scope"],
                        "profile.read stream.read channel.read channel.write"
                    );
                }
                let text = |name: &str| query[name].as_str().unwrap().to_owned();
                return (
                    302,
                    Value::from(format!(
                        "{}?code=code%2F{}&state={}",
                        text("redirect_uri"),
                        text("code_challenge"),
                        text("state")
                    )),
                );
            }
            "id.twitch.tv/oauth2/token"
            | "oauth2.googleapis.com/token"
            | "id.kick.com/oauth/token"
            | "api.restream.io/oauth/token" => {
                let is_twitch = path.starts_with("id.twitch");
                if !is_twitch && body["client_secret"] != "secret" {
                    return refused("invalid client");
                }
                return match body["grant_type"].as_str().unwrap() {
                    "refresh_token" => {
                        if self.refresh.remove(body["refresh_token"].as_str().unwrap()) {
                            self.tokens()
                        } else {
                            refused("Invalid refresh token")
                        }
                    }
                    "authorization_code" => {
                        assert!(body["code"].as_str().unwrap().starts_with("code/"));
                        assert_eq!(body["code_verifier"].as_str().unwrap().len(), 43);
                        self.tokens()
                    }
                    // The user needs a moment.
                    _ if self.device_asked == 0 => {
                        self.device_asked += 1;
                        refused("authorization_pending")
                    }
                    _ => self.tokens(),
                };
            }
            path if path.ends_with("/revoke") => {
                self.refresh.remove(body["token"].as_str().unwrap());
                return (200, Value::Null);
            }
            _ => {}
        }

        if !self.access.contains(token) {
            return (401, json!({"message": "invalid access token"}));
        }
        let key = |text: &str| json!({"data": [{"stream_key": text}]});
        match (method, path) {
            // Twitch
            ("GET", "api.twitch.tv/helix/users") => (
                200,
                json!({"data": [{"id": "77", "login": "streamer", "display_name": "Streamer"}]}),
            ),
            ("GET", "api.twitch.tv/helix/streams") => {
                let streams = if self.is_on_air {
                    json!([{"id": "1", "type": "live"}])
                } else {
                    json!([])
                };
                (200, json!({"data": streams}))
            }
            ("GET", "api.twitch.tv/helix/streams/key") => (200, key("twitch-key")),
            ("PATCH", "api.twitch.tv/helix/channels") => {
                let is_bad = body["tags"].as_array().is_some_and(|tags| {
                    tags.iter()
                        .any(|tag| tag.as_str().is_none_or(|tag| tag.contains(' ')))
                });
                if is_bad {
                    return refused("The tag is not valid");
                }
                (204, Value::Null)
            }
            ("GET", "api.twitch.tv/helix/search/categories") => (
                200,
                json!({"data": [{"id": "509658", "name": "Just Chatting", "box_art_url": ""}]}),
            ),
            ("GET", "api.twitch.tv/helix/schedule") => (
                200,
                json!({"data": {"segments": [
                    {"id": "a", "start_time": "2030-03-01T18:00:00Z", "title": "Cancelled",
                        "canceled_until": "2030-03-01T19:00:00Z", "category": null},
                    {"id": "b", "start_time": "2030-03-02T18:00:00Z", "title": "Chess night",
                        "canceled_until": null,
                        "category": {"id": "743", "name": "Chess"}},
                ]}}),
            ),
            // Kick
            ("GET", "api.kick.com/public/v1/users") => {
                (200, json!({"data": [{"user_id": 5, "name": "kicker"}]}))
            }
            ("GET", "api.kick.com/public/v1/channels") => (
                200,
                json!({"data": [{"slug": "kicker", "stream_title": "",
                    "stream": {"url": "rtmp://127.0.0.1:19361", "key": "kick-key",
                        "is_live": self.is_on_air}}]}),
            ),
            ("PATCH", "api.kick.com/public/v1/channels") => (204, Value::Null),
            ("GET", "api.kick.com/public/v1/categories") => (
                200,
                json!({"data": [{"id": 15, "name": "Just Chatting", "thumbnail": ""}]}),
            ),
            // Restream
            ("GET", "api.restream.io/v2/user/profile") => {
                (200, json!({"id": 9, "username": "restreamer", "email": ""}))
            }
            ("GET", "api.restream.io/v2/user/streamKey") => {
                (200, json!({"streamKey": "restream-key", "srtUrl": null}))
            }
            ("GET", "api.restream.io/v2/user/events/in-progress") => {
                let event =
                    json!({"id": "now", "status": "in-progress", "startedAt": 1_790_000_000});
                (
                    200,
                    if self.is_on_air {
                        json!([event])
                    } else {
                        json!([])
                    },
                )
            }
            ("GET", "api.restream.io/v2/user/events/now") => {
                let status = if self.is_on_air {
                    "in-progress"
                } else {
                    "finished"
                };
                (200, json!({"id": "now", "status": status}))
            }
            ("GET", "api.restream.io/v2/user/events/show/streamKey") => {
                (200, json!({"streamKey": "event-key", "srtUrl": null}))
            }
            ("GET", "api.restream.io/v2/user/events/upcoming") => (
                200,
                json!([{"id": "show", "status": "upcoming", "title": "Talk", "description": "",
                    "coverUrl": null, "scheduledFor": 1_893_520_800, "destinations": []}]),
            ),
            ("GET", "api.restream.io/v2/user/channel/all") => (
                200,
                json!([
                    {"id": 1, "displayName": "My YouTube", "active": true},
                    {"id": 2, "displayName": "My Kick", "active": true},
                    {"id": 3, "displayName": "Off", "active": false},
                ]),
            ),
            ("GET", "api.restream.io/v2/user/channel-meta/1") => {
                (200, json!({"title": "Old", "description": "Old text"}))
            }
            ("GET", "api.restream.io/v2/user/channel-meta/2") => (200, json!({"title": "Old"})),
            ("PATCH", path) if path.contains("channel-meta/") => (200, body.clone()),
            // YouTube
            ("GET", "www.googleapis.com/youtube/v3/channels") => (
                200,
                json!({"items": [{"id": "UC1", "snippet": {"title": "My channel"}}]}),
            ),
            ("GET", "www.googleapis.com/youtube/v3/videoCategories") => {
                let category = |id: &str, title: &str, assignable: bool| json!({"id": id, "snippet": {"title": title, "assignable": assignable}});
                (
                    200,
                    json!({"items": [
                        category("10", "Music", true),
                        category("18", "Short Movies", false),
                        category("20", "Gaming", true),
                    ]}),
                )
            }
            ("GET", "www.googleapis.com/youtube/v3/liveBroadcasts") => {
                let all = self.broadcasts.values();
                let items: Vec<_> = match query["id"].as_str() {
                    Some(id) => all.filter(|broadcast| broadcast["id"] == id).collect(),
                    None => all.collect(),
                };
                (200, json!({"items": items}))
            }
            ("POST", "www.googleapis.com/youtube/v3/liveBroadcasts") if self.is_not_allowed => (
                403,
                json!({"error": {
                    "message": "The user is not enabled for live streaming.",
                    "errors": [{"reason": "liveStreamingNotEnabled"}],
                }}),
            ),
            ("POST", "www.googleapis.com/youtube/v3/liveBroadcasts") => {
                let id = format!("new-{}", self.broadcasts.len());
                let mut broadcast = body.clone();
                broadcast["id"] = id.as_str().into();
                self.broadcasts.insert(id, broadcast.clone());
                (200, broadcast)
            }
            ("PUT", "www.googleapis.com/youtube/v3/liveBroadcasts") => {
                let Some(broadcast) = self.broadcasts.get_mut(body["id"].as_str().unwrap()) else {
                    return refused("Broadcast not found");
                };
                for part in ["snippet", "status", "contentDetails"] {
                    if !body[part].is_null() {
                        broadcast[part] = body[part].clone();
                    }
                }
                (200, broadcast.clone())
            }
            ("POST", "www.googleapis.com/youtube/v3/liveBroadcasts/transition") => {
                let id = query["id"].as_str().unwrap();
                self.broadcasts.get_mut(id).unwrap()["status"]["lifeCycleStatus"] =
                    query["broadcastStatus"].clone();
                (200, json!({}))
            }
            ("POST", "www.googleapis.com/youtube/v3/liveBroadcasts/bind") => {
                let stream = query["streamId"].clone();
                match self.broadcasts.get_mut(query["id"].as_str().unwrap()) {
                    Some(broadcast) => {
                        broadcast["contentDetails"]["boundStreamId"] = stream;
                        (200, broadcast.clone())
                    }
                    None => refused("Broadcast not found"),
                }
            }
            ("GET", "www.googleapis.com/youtube/v3/liveStreams") => {
                let mut streams = self.streams.clone();
                for stream in &mut streams {
                    let status = if self.is_silent { "inactive" } else { "active" };
                    stream["status"] = json!({"streamStatus": status});
                }
                (200, json!({"items": streams}))
            }
            ("POST", "www.googleapis.com/youtube/v3/liveStreams") => {
                let mut stream = body.clone();
                let number = self.streams.len() + 1;
                stream["id"] = format!("stream-{number}").into();
                stream["cdn"]["ingestionInfo"] = json!({
                    "streamName": format!("youtube-key-{number}"),
                    "ingestionAddress": "rtmp://127.0.0.1:19360/live",
                });
                self.streams.push(stream.clone());
                (200, stream)
            }
            ("POST", "www.googleapis.com/upload/youtube/v3/thumbnails/set") => {
                (200, json!({"items": []}))
            }
            _ => (
                404,
                json!({"message": format!("{method} {path} is not known")}),
            ),
        }
    }
}
