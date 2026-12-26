//! Twitch: <https://dev.twitch.tv/docs/api/reference>

use serde_json::{Map, Value, json};
use twinframe_core::{Category, Platform, Service, StreamDetails};
use ureq::http::Method;

use crate::{
    Account, Ingest, Problem, Showing, Upcoming,
    account::{Json, text},
    http::escape,
};

const API: &str = "https://api.twitch.tv/helix";
const UNKNOWN: Problem = Problem::Unknown(Platform::Twitch);

pub fn name(account: &mut Account) -> Result<(String, String), Problem> {
    let answer = account.get(&format!("{API}/users"))?;
    let user = &answer["data"][0];
    Ok((
        text(&user["id"]).ok_or(UNKNOWN)?,
        text(&user["display_name"]).ok_or(UNKNOWN)?,
    ))
}

pub fn ingest(account: &mut Account) -> Result<Ingest, Problem> {
    let page = format!("{API}/streams/key?broadcaster_id={}", escape(account.id()));
    let answer = account.get(&page)?;
    Ok(Ingest {
        server: account.server(Service::Twitch).ok_or(UNKNOWN)?,
        key: text(&answer["data"][0]["stream_key"]).ok_or(UNKNOWN)?,
        broadcast: None,
        warning: None,
    })
}

pub fn showing(account: &mut Account) -> Result<Showing, Problem> {
    let page = format!("{API}/streams?user_id={}", escape(account.id()));
    let answer = account.get(&page)?;
    let streams = answer["data"].as_array().ok_or(UNKNOWN)?;
    Ok(if streams.is_empty() {
        Showing::Hidden
    } else {
        Showing::Live(None)
    })
}

pub fn upcoming(account: &mut Account) -> Result<Vec<Upcoming>, Problem> {
    let page = format!(
        "{API}/schedule?first=20&broadcaster_id={}",
        escape(account.id())
    );
    let answer = account.ask(Method::GET, &page, &Json::Nothing)?;
    // A channel without a schedule.
    if answer.status == 404 {
        return Ok(Vec::new());
    }
    let answer = account.good(answer)?;
    let segments = answer["data"]["segments"].as_array();
    let segments = segments.into_iter().flatten();
    Ok(segments
        .filter(|segment| segment["canceled_until"].is_null())
        .filter_map(|segment| {
            Some(Upcoming {
                id: text(&segment["id"])?,
                title: text(&segment["title"]).unwrap_or_default(),
                description: String::new(),
                time: text(&segment["start_time"]),
                picture: None,
                category: category(&segment["category"]),
                privacy: None,
            })
        })
        .collect())
}

pub fn send_details(account: &mut Account, details: &StreamDetails) -> Result<(), Problem> {
    let mut body = Map::new();
    if !details.title.is_empty() {
        body.insert("title".into(), json!(details.title));
    }
    if let Some(category) = &details.twitch_category {
        body.insert("game_id".into(), json!(category.id));
    }
    if !details.language.is_empty() {
        body.insert("broadcaster_language".into(), json!(details.language));
    }
    if !details.tags.is_empty() {
        // Twitch takes only letters and numbers, up to 25 of them.
        let tags = details.tags.iter().map(|tag| {
            let signs = tag.chars().filter(|sign| sign.is_alphanumeric());
            signs.take(25).collect::<String>()
        });
        let tags: Vec<_> = tags.filter(|tag| !tag.is_empty()).take(10).collect();
        body.insert("tags".into(), json!(tags));
    }
    if body.is_empty() {
        return Ok(());
    }
    let page = format!("{API}/channels?broadcaster_id={}", escape(account.id()));
    account.send(Method::PATCH, &page, body.into()).map(|_| ())
}

pub fn find_categories(account: &mut Account, words: &str) -> Result<Vec<Category>, Problem> {
    let page = format!("{API}/search/categories?first=20&query={}", escape(words));
    let answer = account.get(&page)?;
    let found = answer["data"].as_array();
    Ok(found.into_iter().flatten().filter_map(category).collect())
}

pub fn category(value: &Value) -> Option<Category> {
    Some(Category {
        id: text(&value["id"])?,
        name: text(&value["name"])?,
    })
}
