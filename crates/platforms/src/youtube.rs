//! YouTube: <https://developers.google.com/youtube/v3/live/docs>

use serde_json::{Value, json};
use twinframe_core::{Category, Layout, Platform, StreamDetails};
use ureq::http::Method;

use crate::{Account, Ingest, Problem, Showing, Upcoming, account::text, http::escape, time};

const API: &str = "https://www.googleapis.com/youtube/v3";
const UPLOAD: &str = "https://www.googleapis.com/upload/youtube/v3";
const UNKNOWN: Problem = Problem::Unknown(Platform::YouTube);

pub fn name(account: &mut Account) -> Result<(String, String), Problem> {
    let answer = account.get(&format!("{API}/channels?part=snippet&mine=true"))?;
    let channel = &answer["items"][0];
    let id = text(&channel["id"]).ok_or(Problem::Invalid(
        "This Google account has no YouTube channel. Create one on YouTube first.",
    ))?;
    Ok((id, text(&channel["snippet"]["title"]).ok_or(UNKNOWN)?))
}

pub fn upcoming(account: &mut Account) -> Result<Vec<Upcoming>, Problem> {
    let answer = account.get(&format!(
        "{API}/liveBroadcasts?part=snippet,status&broadcastStatus=upcoming&maxResults=50"
    ))?;
    let broadcasts = answer["items"].as_array().ok_or(UNKNOWN)?;
    // The list is of use without them.
    let categories = categories(account).unwrap_or_default();
    Ok(broadcasts
        .iter()
        .filter_map(|broadcast| {
            let about = &broadcast["snippet"];
            let pictures = &about["thumbnails"];
            let picture = ["medium", "high", "default"]
                .iter()
                .find_map(|size| text(&pictures[size]["url"]));
            Some(Upcoming {
                id: text(&broadcast["id"])?,
                title: text(&about["title"]).unwrap_or_default(),
                description: text(&about["description"]).unwrap_or_default(),
                time: text(&about["scheduledStartTime"]),
                picture,
                category: text(&about["categoryId"]).and_then(|id| {
                    categories
                        .iter()
                        .find(|category| category.id == id)
                        .cloned()
                }),
                privacy: serde_json::from_value(broadcast["status"]["privacyStatus"].clone()).ok(),
            })
        })
        .collect())
}

/// What a stream can be filed under. The API has no field for the game: only the
/// website can set it.
pub fn categories(account: &mut Account) -> Result<Vec<Category>, Problem> {
    // The list needs a country. These are the same in nearly all of them.
    let answer = account.get(&format!("{API}/videoCategories?part=snippet&regionCode=US"))?;
    let categories = answer["items"].as_array().ok_or(UNKNOWN)?;
    Ok(categories
        .iter()
        .filter(|category| category["snippet"]["assignable"] == true)
        .filter_map(|category| {
            Some(Category {
                id: text(&category["id"])?,
                name: text(&category["snippet"]["title"])?,
            })
        })
        .collect())
}

/// What to do about a problem that YouTube names.
pub fn advice(reason: &str) -> Option<&'static str> {
    Some(match reason {
        "liveStreamingNotEnabled" => {
            "Live streaming is not turned on for your YouTube channel. Turn it on at \
             youtube.com/features. The first time, YouTube takes up to 24 hours."
        }
        "insufficientPermissions" | "insufficientLivePermissions" => {
            "Your Google account does not let the app stream. Sign out of YouTube in Settings, sign \
             in again and allow what Google asks for."
        }
        "quotaExceeded" | "dailyLimitExceeded" => {
            "The app has used up what YouTube allows it for today. Use a stream key, or try again \
             tomorrow."
        }
        _ => return None,
    })
}

/// Whether viewers can see a broadcast that gets the stream. YouTube normally
/// starts it alone; with `start`, this asks for it.
pub fn showing(account: &mut Account, id: &str, start: bool) -> Result<Showing, Problem> {
    let broadcast = find(account, id, "status,contentDetails")?;
    match broadcast["status"]["lifeCycleStatus"].as_str() {
        Some("live") => return Ok(Showing::Live(Some(id.into()))),
        Some("liveStarting" | "testStarting") => return Ok(Showing::Hidden),
        Some("complete" | "revoked") => return Ok(Showing::Ended),
        _ => {}
    }
    let stream = text(&broadcast["contentDetails"]["boundStreamId"]).ok_or(UNKNOWN)?;
    let page = format!("{API}/liveStreams?part=id,status&id={}", escape(&stream));
    let answer = account.get(&page)?;
    if answer["items"][0]["status"]["streamStatus"] != "active" {
        return Err(Problem::Invalid("YouTube does not receive your video."));
    }
    if start {
        let page = format!(
            "{API}/liveBroadcasts/transition?part=id,status&broadcastStatus=live&id={}",
            escape(id)
        );
        account.send(Method::POST, &page, json!({}))?;
    }
    Ok(Showing::Hidden)
}

/// Binds the scheduled broadcast, or a new one, to the stream of this app.
pub fn ingest(
    account: &mut Account,
    layout: Layout,
    scheduled: Option<&str>,
    details: &StreamDetails,
) -> Result<Ingest, Problem> {
    let (stream, server, key) = stream(account, layout)?;
    let mut warning = None;
    let broadcast = match scheduled {
        Some(id) => {
            start_with_stream(account, id)?;
            id.to_owned()
        }
        None => {
            let id = create(account, details, &time::text(time::now()))?;
            // The stream is more important than its picture.
            warning = send_picture(account, details, &id).err();
            id
        }
    };
    let page = format!(
        "{API}/liveBroadcasts/bind?part=id&id={}&streamId={}",
        escape(&broadcast),
        escape(&stream)
    );
    account.send(Method::POST, &page, json!({}))?;
    release(account, &stream, &broadcast);
    Ok(Ingest {
        server,
        key,
        broadcast: Some(broadcast),
        warning: warning.map(|problem| problem.to_string()),
    })
}

/// Takes the stream from other broadcasts, such as one that never started. They
/// would go live together with this one.
fn release(account: &mut Account, stream: &str, broadcast: &str) {
    let page = format!(
        "{API}/liveBroadcasts?part=id,contentDetails&broadcastStatus=upcoming&maxResults=50"
    );
    let upcoming = account.get(&page).unwrap_or_default();
    for other in upcoming["items"].as_array().into_iter().flatten() {
        if other["contentDetails"]["boundStreamId"] == stream
            && let Some(id) = text(&other["id"]).filter(|id| id != broadcast)
        {
            let page = format!("{API}/liveBroadcasts/bind?part=id&id={}", escape(&id));
            // The new stream can start all the same.
            let _ = account.send(Method::POST, &page, json!({}));
        }
    }
}

/// The stream of this app for a layout, which it makes once and uses again.
fn stream(account: &mut Account, layout: Layout) -> Result<(String, String, String), Problem> {
    let title = match layout {
        Layout::Horizontal => "TwinFrame Studio, horizontal",
        Layout::Vertical => "TwinFrame Studio, vertical",
    };
    let answer = account.get(&format!(
        "{API}/liveStreams?part=id,snippet,cdn&mine=true&maxResults=50"
    ))?;
    let streams = answer["items"].as_array();
    let old = streams.and_then(|streams| {
        let mut streams = streams.iter();
        streams.find(|stream| stream["snippet"]["title"] == title)
    });
    let stream = match old {
        Some(stream) => stream.clone(),
        None => account.send(
            Method::POST,
            &format!("{API}/liveStreams?part=id,snippet,cdn,contentDetails"),
            json!({
                "snippet": {"title": title},
                "cdn": {
                    "ingestionType": "rtmp",
                    "resolution": "variable",
                    "frameRate": "variable",
                },
                "contentDetails": {"isReusable": true},
            }),
        )?,
    };
    let ingestion = &stream["cdn"]["ingestionInfo"];
    let server =
        text(&ingestion["rtmpsIngestionAddress"]).or_else(|| text(&ingestion["ingestionAddress"]));
    Ok((
        text(&stream["id"]).ok_or(UNKNOWN)?,
        server.ok_or(UNKNOWN)?,
        text(&ingestion["streamName"]).ok_or(UNKNOWN)?,
    ))
}

/// Lets a broadcast start and end together with the stream, without a preview that
/// only the owner sees. Its other options must be sent as well, because YouTube
/// resets what is missing.
fn start_with_stream(account: &mut Account, id: &str) -> Result<(), Problem> {
    let broadcast = find(account, id, "contentDetails,status")?;
    let mut options = broadcast["contentDetails"].clone();
    if ["complete", "revoked"]
        .iter()
        .any(|status| broadcast["status"]["lifeCycleStatus"] == *status)
    {
        return Err(Problem::Invalid(
            "This stream has ended on YouTube. Refresh the list.",
        ));
    }
    // YouTube refuses changes once it has started, as after a crash of the app.
    let has_started = ["testStarting", "testing", "liveStarting", "live"]
        .iter()
        .any(|status| broadcast["status"]["lifeCycleStatus"] == *status);
    if has_started
        || options["enableAutoStart"] == true
            && options["enableAutoStop"] == true
            && options["monitorStream"]["enableMonitorStream"] == false
    {
        return Ok(());
    }
    options["monitorStream"]["enableMonitorStream"] = false.into();
    options["enableAutoStart"] = true.into();
    options["enableAutoStop"] = true.into();
    let page = format!("{API}/liveBroadcasts?part=id,contentDetails");
    account
        .send(
            Method::PUT,
            &page,
            json!({"id": id, "contentDetails": options}),
        )
        .map(|_| ())
}

fn find(account: &mut Account, id: &str, part: &str) -> Result<Value, Problem> {
    let page = format!("{API}/liveBroadcasts?part=id,{part}&id={}", escape(id));
    let broadcast = account.get(&page)?["items"][0].clone();
    if broadcast.is_null() {
        return Err(Problem::Invalid(
            "This stream is not on YouTube any more. Refresh the list.",
        ));
    }
    Ok(broadcast)
}

fn create(account: &mut Account, details: &StreamDetails, time: &str) -> Result<String, Problem> {
    let mut about = json!({
        "title": title(details).unwrap_or("Live stream"),
        "description": details.description,
        "scheduledStartTime": time,
    });
    if let Some(category) = &details.youtube_category {
        about["categoryId"] = category.id.as_str().into();
    }
    let answer = account.send(
        Method::POST,
        &format!("{API}/liveBroadcasts?part=id,snippet,status,contentDetails"),
        json!({
            "snippet": about,
            "status": {
                "privacyStatus": details.privacy,
                "selfDeclaredMadeForKids": details.made_for_children,
            },
            "contentDetails": {
                "enableAutoStart": true,
                "enableAutoStop": true,
                "monitorStream": {"enableMonitorStream": false},
            },
        }),
    )?;
    text(&answer["id"]).ok_or(UNKNOWN)
}

fn title(details: &StreamDetails) -> Option<&str> {
    Some(details.title.as_str()).filter(|title| !title.is_empty())
}

pub fn schedule(account: &mut Account, details: &StreamDetails, time: &str) -> Result<(), Problem> {
    if title(details).is_none() {
        return Err(Problem::Invalid("Enter a title first."));
    }
    let id = create(account, details, time)?;
    send_picture(account, details, &id)
}

pub fn send_details(
    account: &mut Account,
    details: &StreamDetails,
    broadcast: Option<&str>,
) -> Result<(), Problem> {
    let Some(id) = broadcast else {
        return Err(Problem::Invalid(
            "YouTube gets the details when you go live. To change a scheduled stream, pick it \
             first.",
        ));
    };
    let old = find(account, id, "snippet,status")?;
    // The time and the category must be sent again, or YouTube removes them.
    let mut about = json!({});
    for name in ["scheduledStartTime", "scheduledEndTime", "categoryId"] {
        if let Some(value) = text(&old["snippet"][name]) {
            about[name] = value.into();
        }
    }
    if let Some(category) = &details.youtube_category {
        about["categoryId"] = category.id.as_str().into();
    }
    about["title"] = match title(details) {
        Some(title) => title.into(),
        None => old["snippet"]["title"].clone(),
    };
    about["description"] = if details.description.is_empty() {
        old["snippet"]["description"].clone()
    } else {
        details.description.as_str().into()
    };
    account.send(
        Method::PUT,
        &format!("{API}/liveBroadcasts?part=id,snippet,status"),
        json!({
            "id": id,
            "snippet": about,
            "status": {"privacyStatus": details.privacy},
        }),
    )?;
    send_picture(account, details, id)
}

fn send_picture(account: &mut Account, details: &StreamDetails, id: &str) -> Result<(), Problem> {
    let Some(picture) = &details.picture else {
        return Ok(());
    };
    let page = format!(
        "{UPLOAD}/thumbnails/set?uploadType=media&videoId={}",
        escape(id)
    );
    account.upload(&page, picture).map(|_| ())
}
