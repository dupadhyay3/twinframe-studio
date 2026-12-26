//! Restream: <https://developers.restream.io>

use serde_json::{Map, json};
use twinframe_core::{Platform, Service, StreamDetails};
use ureq::http::Method;

use crate::{
    Account, Channel, Ingest, Problem, Showing, Upcoming, account::text, http::escape, time,
};

const API: &str = "https://api.restream.io/v2/user";
const UNKNOWN: Problem = Problem::Unknown(Platform::Restream);

pub fn name(account: &mut Account) -> Result<(String, String), Problem> {
    let user = account.get(&format!("{API}/profile"))?;
    Ok((
        text(&user["id"]).ok_or(UNKNOWN)?,
        text(&user["username"]).ok_or(UNKNOWN)?,
    ))
}

pub fn ingest(account: &mut Account, event: Option<&str>) -> Result<Ingest, Problem> {
    let page = match event {
        Some(event) => format!("{API}/events/{}/streamKey", escape(event)),
        None => format!("{API}/streamKey"),
    };
    let answer = account.get(&page)?;
    Ok(Ingest {
        server: account.server(Service::Restream).ok_or(UNKNOWN)?,
        key: text(&answer["streamKey"]).ok_or(UNKNOWN)?,
        broadcast: None,
        warning: None,
    })
}

/// Restream makes an event for each stream, also for one that nobody scheduled.
pub fn showing(account: &mut Account, event: Option<&str>) -> Result<Showing, Problem> {
    if let Some(event) = event {
        let about = account.get(&format!("{API}/events/{}", escape(event)))?;
        if about["status"] != "finished" {
            return Ok(Showing::Live(Some(event.into())));
        }
    }
    // A stream that connects again can get another one.
    let answer = account.get(&format!("{API}/events/in-progress"))?;
    let events = answer.as_array().ok_or(UNKNOWN)?;
    let newest = events
        .iter()
        .max_by_key(|event| event["startedAt"].as_u64());
    Ok(match newest.and_then(|event| text(&event["id"])) {
        Some(id) => Showing::Live(Some(id)),
        None if event.is_some() => Showing::Ended,
        None => Showing::Hidden,
    })
}

pub fn upcoming(account: &mut Account) -> Result<Vec<Upcoming>, Problem> {
    let answer = account.get(&format!("{API}/events/upcoming"))?;
    let events = answer.as_array().ok_or(UNKNOWN)?;
    Ok(events
        .iter()
        .filter_map(|event| {
            Some(Upcoming {
                id: text(&event["id"])?,
                title: text(&event["title"]).unwrap_or_default(),
                description: text(&event["description"]).unwrap_or_default(),
                time: event["scheduledFor"].as_u64().map(time::text),
                picture: text(&event["coverUrl"]),
                category: None,
                privacy: None,
            })
        })
        .collect())
}

/// The active channels. One that cannot change its title is left out.
pub fn channels(account: &mut Account) -> Result<Vec<Channel>, Problem> {
    let answer = account.get(&format!("{API}/channel/all"))?;
    let mut channels = Vec::new();
    for channel in answer.as_array().ok_or(UNKNOWN)? {
        let Some(id) = channel["id"].as_u64() else {
            continue;
        };
        if channel["active"] == false {
            continue;
        }
        let Ok(about) = account.get(&format!("{API}/channel-meta/{id}")) else {
            continue;
        };
        let name = text(&channel["displayName"]).or_else(|| text(&channel["name"]));
        channels.push(Channel {
            id,
            name: name.unwrap_or_else(|| "Channel".into()),
            title: text(&about["title"]).unwrap_or_default(),
            description: text(&about["description"]),
        });
    }
    Ok(channels)
}

pub fn send_details(account: &mut Account, details: &StreamDetails) -> Result<(), Problem> {
    let mut problem = None;
    for channel in channels(account)? {
        let own = details.restream_titles.get(&channel.id);
        let title = own
            .filter(|title| !title.is_empty())
            .unwrap_or(&details.title);
        let mut body = Map::new();
        if !title.is_empty() {
            body.insert("title".into(), json!(title));
        }
        if channel.description.is_some() && !details.description.is_empty() {
            body.insert("description".into(), json!(details.description));
        }
        if body.is_empty() {
            continue;
        }
        let page = format!("{API}/channel-meta/{}", channel.id);
        // The other channels still get theirs.
        if let Err(error) = account.send(Method::PATCH, &page, body.into()) {
            problem = Some(match error {
                Problem::Refused(platform, reason) => {
                    Problem::Refused(platform, format!("{}: {reason}", channel.name))
                }
                other => other,
            });
        }
    }
    problem.map_or(Ok(()), Err)
}
