//! Kick: <https://github.com/KickEngineering/KickDevDocs>

use serde_json::{Map, json};
use twinframe_core::{Category, Platform, StreamDetails};
use ureq::http::Method;

use crate::{Account, Ingest, Problem, Showing, account::text, http::escape, twitch::category};

const API: &str = "https://api.kick.com/public/v1";
const UNKNOWN: Problem = Problem::Unknown(Platform::Kick);

pub fn name(account: &mut Account) -> Result<(String, String), Problem> {
    let answer = account.get(&format!("{API}/users"))?;
    let user = &answer["data"][0];
    Ok((
        text(&user["user_id"]).ok_or(UNKNOWN)?,
        text(&user["name"]).ok_or(UNKNOWN)?,
    ))
}

pub fn ingest(account: &mut Account) -> Result<Ingest, Problem> {
    let answer = account.get(&format!("{API}/channels"))?;
    let stream = &answer["data"][0]["stream"];
    let filled = |name: &str| text(&stream[name]).filter(|text| !text.is_empty());
    let mut server = filled("url").ok_or(UNKNOWN)?;
    // Kick can leave out the path, which is always the same.
    let address = server.split_once("://").map_or("", |(_, address)| address);
    if !address.trim_end_matches('/').contains('/') {
        server = format!("{}/app", server.trim_end_matches('/'));
    }
    Ok(Ingest {
        server,
        key: filled("key").ok_or(UNKNOWN)?,
        broadcast: None,
        warning: None,
    })
}

pub fn showing(account: &mut Account) -> Result<Showing, Problem> {
    let answer = account.get(&format!("{API}/channels"))?;
    let is_live = answer["data"][0]["stream"]["is_live"].as_bool();
    Ok(if is_live.ok_or(UNKNOWN)? {
        Showing::Live(None)
    } else {
        Showing::Hidden
    })
}

pub fn send_details(account: &mut Account, details: &StreamDetails) -> Result<(), Problem> {
    let mut body = Map::new();
    if !details.title.is_empty() {
        body.insert("stream_title".into(), json!(details.title));
    }
    let category = details.kick_category.as_ref();
    if let Some(id) = category.and_then(|category| category.id.parse::<u64>().ok()) {
        body.insert("category_id".into(), json!(id));
    }
    if !details.tags.is_empty() {
        let tags: Vec<_> = details.tags.iter().take(10).collect();
        body.insert("custom_tags".into(), json!(tags));
    }
    if body.is_empty() {
        return Ok(());
    }
    let page = format!("{API}/channels");
    account.send(Method::PATCH, &page, body.into()).map(|_| ())
}

pub fn find_categories(account: &mut Account, words: &str) -> Result<Vec<Category>, Problem> {
    let answer = account.get(&format!("{API}/categories?q={}", escape(words)))?;
    let found = answer["data"].as_array();
    Ok(found.into_iter().flatten().filter_map(category).collect())
}
