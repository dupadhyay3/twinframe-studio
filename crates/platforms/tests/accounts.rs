//! Every platform against a stand-in (ACC-01 to ACC-07).

mod stand_in;

use std::{
    io::{Read, Write},
    net::TcpStream,
    path::Path,
    sync::{Arc, Mutex, atomic::AtomicBool},
    thread,
    time::Duration,
};

use stand_in::StandIn;
use twinframe_core::{Category, Layout, Platform, Privacy, StreamDetails};
use twinframe_platforms::{
    Account, Client, Keep, Problem, Prompt, Saved, Servers, Showing, sign_in,
};

/// Two tests cannot wait for the browser at the same time.
static BROWSER: Mutex<()> = Mutex::new(());

type Kept = Arc<Mutex<Option<Saved>>>;

fn client() -> Client {
    Client {
        id: "client".into(),
        secret: "secret".into(),
    }
}

fn keep(kept: &Kept) -> Keep {
    let kept = kept.clone();
    Box::new(move |saved| *kept.lock().unwrap() = Some(saved.clone()))
}

fn get(address: &str) -> String {
    let rest = address.strip_prefix("http://").unwrap();
    let (host, page) = rest.split_once('/').unwrap();
    let mut stream = TcpStream::connect(host.replace("localhost", "127.0.0.1")).unwrap();
    write!(stream, "GET /{page} HTTP/1.1\r\nHost: {host}\r\n\r\n").unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).unwrap();
    answer
}

/// Does what the browser does.
fn browse(prompt: Prompt) {
    if prompt.code.is_some() {
        return;
    }
    thread::spawn(move || {
        let answer = get(&prompt.address);
        let (_, back) = answer.split_once("Location: ").unwrap();
        let back = back.lines().next().unwrap();
        // What another page could try, and the icon that browsers ask for.
        assert!(get("http://localhost:47813/callback?code=x&state=y").contains("not belong"));
        assert!(get("http://localhost:47813/favicon.ico").is_empty());
        assert!(get(back).contains("go back to TwinFrame"));
    });
}

fn signed_in(server: &StandIn, platform: Platform, kept: &Kept) -> Account {
    let _guard = BROWSER.lock().unwrap_or_else(|error| error.into_inner());
    let servers = Servers::stand_in(&server.address).unwrap();
    let cancelled = AtomicBool::new(false);
    sign_in(platform, client(), servers, keep(kept), &cancelled, browse)
        .unwrap_or_else(|problem| panic!("{problem}"))
}

fn details() -> StreamDetails {
    StreamDetails {
        title: "Test stream".into(),
        description: "What it is about".into(),
        tags: vec!["two words".into(), "Rust".into()],
        language: "en".into(),
        privacy: Privacy::Unlisted,
        twitch_category: Some(Category {
            id: "743".into(),
            name: "Chess".into(),
        }),
        kick_category: Some(Category {
            id: "15".into(),
            name: "Just Chatting".into(),
        }),
        ..StreamDetails::default()
    }
}

#[test]
fn signs_in_everywhere_and_gets_the_key() {
    let server = StandIn::start(0);
    for (platform, name, key) in [
        (Platform::Twitch, "Streamer", "twitch-key"),
        (Platform::YouTube, "My channel", "youtube-key-1"),
        (Platform::Kick, "kicker", "kick-key"),
        (Platform::Restream, "restreamer", "restream-key"),
    ] {
        let kept = Kept::default();
        let mut account = signed_in(&server, platform, &kept);
        assert_eq!(account.saved().name, name);
        assert!(kept.lock().unwrap().as_ref() == Some(account.saved()));
        let ingest = account.ingest(Layout::Horizontal, None, &details());
        let ingest = ingest.unwrap_or_else(|problem| panic!("{problem}"));
        assert_eq!(ingest.key, key);
        if platform == Platform::Kick {
            assert_eq!(ingest.server, "rtmp://127.0.0.1:19361/app");
        }

        // Each token for a new one works once, so the newest has to be kept.
        for _ in 0..2 {
            let before = kept.lock().unwrap().clone().unwrap().refresh;
            server.end_tokens();
            account
                .ingest(Layout::Horizontal, None, &details())
                .unwrap();
            assert_ne!(kept.lock().unwrap().as_ref().unwrap().refresh, before);
        }
        // After a restart of the app.
        let saved = kept.lock().unwrap().clone().unwrap();
        let servers = Servers::stand_in(&server.address).unwrap();
        let mut account = Account::new(platform, client(), servers, saved, keep(&kept));
        account
            .ingest(Layout::Horizontal, None, &details())
            .unwrap();

        server.end_accounts();
        let ended = account.ingest(Layout::Horizontal, None, &details());
        assert!(ended.err() == Some(Problem::SignedOut(platform)));
    }
}

#[test]
fn goes_live_to_a_scheduled_broadcast() {
    let server = StandIn::start(0);
    let mut account = signed_in(&server, Platform::YouTube, &Kept::default());
    let upcoming = account.upcoming().unwrap();
    let titles: Vec<_> = upcoming.iter().map(|entry| entry.title.as_str()).collect();
    assert_eq!(
        titles,
        ["First show", "Second show"],
        "the next one is first"
    );
    assert!(upcoming[0].picture.is_some());
    assert_eq!(upcoming[0].privacy, Some(Privacy::Private));

    let ingest = account
        .ingest(Layout::Vertical, Some("soon"), &details())
        .unwrap();
    assert_eq!(ingest.broadcast.as_deref(), Some("soon"));
    let changes = server.sent("liveBroadcasts?part=id,contentDetails");
    let change = changes.iter().find(|(method, _)| method == "PUT").unwrap();
    let options = &change.1["contentDetails"];
    assert_eq!(options["enableAutoStart"], true);
    assert_eq!(options["enableDvr"], false, "the other options stay");
    assert_eq!(server.sent("liveBroadcasts/bind").len(), 1);

    // The same stream again, and another for the other layout.
    account.ingest(Layout::Vertical, None, &details()).unwrap();
    account
        .ingest(Layout::Horizontal, None, &details())
        .unwrap();
    let streams = server.sent("liveStreams");
    assert_eq!(
        streams
            .iter()
            .filter(|(method, _)| method == "POST")
            .count(),
        2
    );

    let gone = account.ingest(Layout::Vertical, Some("gone"), &details());
    assert!(matches!(gone.err(), Some(Problem::Invalid(_))));
}

#[test]
fn shows_a_broadcast_to_viewers() {
    let server = StandIn::start(0);
    let mut account = signed_in(&server, Platform::YouTube, &Kept::default());
    let ingest = account.ingest(Layout::Vertical, None, &details()).unwrap();
    let id = ingest.broadcast.unwrap();
    let made = server.sent("liveBroadcasts?part=id,snippet,status,contentDetails");
    let monitor = &made[0].1["contentDetails"]["monitorStream"];
    assert_eq!(monitor["enableMonitorStream"], false);

    server.set_silent(true);
    assert!(
        account.showing(Some(&id), true).is_err(),
        "it gets no video"
    );
    server.set_silent(false);
    assert_eq!(account.showing(Some(&id), false), Ok(Showing::Hidden));
    assert!(server.sent("transition").is_empty());
    assert_eq!(account.showing(Some(&id), true), Ok(Showing::Hidden));
    assert_eq!(
        account.showing(Some(&id), true),
        Ok(Showing::Live(Some(id.clone())))
    );

    // The next one takes the stream from one that never started.
    let old = account.ingest(Layout::Horizontal, Some("soon"), &details());
    assert!(old.is_ok());
    account
        .ingest(Layout::Horizontal, Some("later"), &details())
        .unwrap();
    let bound = server.sent("bind?part=id&id=soon");
    assert_eq!(bound.len(), 2);
    assert!(server.sent("bind?part=id&id=later").len() == 1);
}

#[test]
fn streams_both_layouts_of_one_channel() {
    let server = StandIn::start(0);
    let mut account = signed_in(&server, Platform::YouTube, &Kept::default());
    let [horizontal, vertical] =
        Layout::ALL.map(|layout| account.ingest(layout, None, &details()).unwrap());
    assert_ne!(horizontal.key, vertical.key);
    let ids = [horizontal, vertical].map(|ingest| ingest.broadcast.unwrap());
    assert_ne!(ids[0], ids[1]);
    for id in ids {
        // The second one leaves the stream of the first one alone.
        assert_eq!(server.sent(&format!("bind?part=id&id={id}")).len(), 1);
        assert_eq!(account.showing(Some(&id), true), Ok(Showing::Hidden));
        assert_eq!(
            account.showing(Some(&id), false),
            Ok(Showing::Live(Some(id.clone())))
        );
    }
}

#[test]
fn notices_the_end_of_a_stream() {
    let server = StandIn::start(0);
    let mut youtube = signed_in(&server, Platform::YouTube, &Kept::default());
    let ingest = youtube.ingest(Layout::Vertical, None, &details()).unwrap();
    let id = ingest.broadcast.unwrap();
    youtube.showing(Some(&id), true).unwrap();
    server.end_streams();
    assert_eq!(youtube.showing(Some(&id), true), Ok(Showing::Ended));
    let again = youtube.ingest(Layout::Vertical, Some(&id), &details());
    assert!(matches!(again.err(), Some(Problem::Invalid(_))));

    let mut restream = signed_in(&server, Platform::Restream, &Kept::default());
    assert_eq!(restream.showing(None, false), Ok(Showing::Hidden));
    server.set_on_air(true);
    let live = Ok(Showing::Live(Some("now".into())));
    assert_eq!(restream.showing(None, false), live);
    assert_eq!(restream.showing(Some("now"), false), live);
    server.set_on_air(false);
    assert_eq!(restream.showing(Some("now"), false), Ok(Showing::Ended));

    // These only say whether there is a stream.
    for platform in [Platform::Twitch, Platform::Kick] {
        let mut account = signed_in(&server, platform, &Kept::default());
        server.set_on_air(true);
        assert_eq!(account.showing(None, false), Ok(Showing::Live(None)));
        server.set_on_air(false);
        assert_eq!(account.showing(None, false), Ok(Showing::Hidden));
    }
}

#[test]
fn says_when_streaming_is_not_turned_on() {
    let server = StandIn::start(0);
    let mut account = signed_in(&server, Platform::YouTube, &Kept::default());
    server.forbid_streaming();
    let refused = account.ingest(Layout::Vertical, None, &details());
    let problem = refused.err().unwrap().to_string();
    assert!(problem.contains("youtube.com/features"), "{problem}");
}

#[test]
fn sends_youtube_only_its_fields() {
    let server = StandIn::start(0);
    let mut account = signed_in(&server, Platform::YouTube, &Kept::default());
    let picture = Path::new(env!("CARGO_TARGET_TMPDIR")).join("picture.PNG");
    std::fs::write(&picture, [0; 100]).unwrap();
    let details = StreamDetails {
        picture: Some(picture),
        ..details()
    };
    account.send_details(&details, Some("soon")).unwrap();
    let sent = server.sent("liveBroadcasts?part=id,snippet,status");
    let (method, body) = sent.last().unwrap();
    assert_eq!(method, "PUT");
    assert_eq!(body["snippet"]["title"], "Test stream");
    assert_eq!(
        body["snippet"]["scheduledStartTime"],
        "2030-01-01T18:00:00Z"
    );
    assert_eq!(
        body["snippet"]["categoryId"], "20",
        "YouTube would remove it"
    );
    assert!(body["snippet"]["tags"].is_null());
    assert_eq!(body["status"]["privacyStatus"], "unlisted");
    let pictures = server.sent("thumbnails/set");
    assert_eq!(pictures[0].1["type"], "image/png");
    assert_eq!(pictures[0].1["bytes"], 100);

    assert!(account.send_details(&details, None).is_err());
    account.schedule(&details, "2031-01-01T18:00:00Z").unwrap();
    assert_eq!(account.upcoming().unwrap().len(), 3);
}

#[test]
fn sends_the_category_of_youtube() {
    let server = StandIn::start(0);
    let mut account = signed_in(&server, Platform::YouTube, &Kept::default());
    let categories = account.find_categories("").unwrap();
    let names: Vec<_> = categories.iter().map(|entry| entry.name.as_str()).collect();
    assert_eq!(
        names,
        ["Music", "Gaming"],
        "only those that a stream can have"
    );
    let entry = &account.upcoming().unwrap()[0];
    assert_eq!(entry.category.as_ref(), Some(&categories[1]));

    let details = StreamDetails {
        youtube_category: Some(categories[0].clone()),
        ..details()
    };
    account.send_details(&details, Some("soon")).unwrap();
    account.schedule(&details, "2031-01-01T18:00:00Z").unwrap();
    account.ingest(Layout::Vertical, None, &details).unwrap();
    let sent = server.sent("liveBroadcasts?part=id,snippet,status");
    let written = sent.iter().filter(|(method, _)| method != "GET");
    let written: Vec<_> = written
        .map(|(_, body)| &body["snippet"]["categoryId"])
        .collect();
    assert_eq!(written, ["10", "10", "10"]);
}

#[test]
fn sends_twitch_and_kick_only_their_fields() {
    let server = StandIn::start(0);
    let mut account = signed_in(&server, Platform::Twitch, &Kept::default());
    account.send_details(&details(), None).unwrap();
    let sent = server.sent("helix/channels");
    let expected = serde_json::json!({
        "title": "Test stream", "game_id": "743", "broadcaster_language": "en",
        "tags": ["twowords", "Rust"],
    });
    assert_eq!(sent, [("PATCH".to_owned(), expected)]);
    let upcoming = account.upcoming().unwrap();
    assert_eq!(upcoming.len(), 1, "without the cancelled one");
    assert_eq!(upcoming[0].category.as_ref().unwrap().name, "Chess");
    assert_eq!(account.find_categories("just").unwrap()[0].id, "509658");

    let mut account = signed_in(&server, Platform::Kick, &Kept::default());
    account.send_details(&details(), None).unwrap();
    let expected = serde_json::json!({
        "stream_title": "Test stream", "category_id": 15, "custom_tags": ["two words", "Rust"],
    });
    let sent = server.sent("v1/channels");
    assert_eq!(sent, [("PATCH".to_owned(), expected)]);
    assert_eq!(account.find_categories("just").unwrap()[0].id, "15");
    // Nothing to send.
    account
        .send_details(&StreamDetails::default(), None)
        .unwrap();
    assert_eq!(server.sent("v1/channels").len(), 1);
}

#[test]
fn sends_restream_a_title_for_each_channel() {
    let server = StandIn::start(0);
    let mut account = signed_in(&server, Platform::Restream, &Kept::default());
    let mut details = details();
    details.restream_titles.insert(2, "Only for Kick".into());
    account.send_details(&details, None).unwrap();
    let changes = |channel: u64| {
        let sent = server.sent(&format!("channel-meta/{channel}"));
        let mut changes = sent.into_iter().filter(|(method, _)| method == "PATCH");
        changes.next().map(|(_, body)| body)
    };
    let first = serde_json::json!({"title": "Test stream", "description": "What it is about"});
    assert_eq!(changes(1), Some(first));
    let second = serde_json::json!({"title": "Only for Kick"});
    assert_eq!(changes(2), Some(second), "Kick has no description");
    assert_eq!(changes(3), None);

    let upcoming = account.upcoming().unwrap();
    assert_eq!(upcoming[0].time.as_deref(), Some("2030-01-01T18:00:00Z"));
    let ingest = account
        .ingest(Layout::Horizontal, Some("show"), &details)
        .unwrap();
    assert_eq!(ingest.key, "event-key");
    account.sign_out();
    assert_eq!(server.sent("api.restream.io/oauth/revoke").len(), 1);
}

#[test]
fn signing_in_can_be_cancelled() {
    let _guard = BROWSER.lock().unwrap_or_else(|error| error.into_inner());
    let server = StandIn::start(0);
    let cancelled = Arc::new(AtomicBool::new(false));
    let flag = cancelled.clone();
    let result = sign_in(
        Platform::Kick,
        client(),
        Servers::stand_in(&server.address).unwrap(),
        keep(&Kept::default()),
        &cancelled,
        move |_| {
            thread::spawn(move || {
                thread::sleep(Duration::from_millis(200));
                flag.store(true, std::sync::atomic::Ordering::Relaxed);
            });
        },
    );
    assert!(result.err() == Some(Problem::Cancelled));
}

#[test]
fn only_this_computer_can_stand_in() {
    assert!(Servers::stand_in("http://127.0.0.1:80").is_some());
    for address in [
        "http://127.0.0.1:80.example.com",
        "http://example.com:80",
        "https://127.0.0.1",
    ] {
        assert!(Servers::stand_in(address).is_none(), "{address}");
    }
}
