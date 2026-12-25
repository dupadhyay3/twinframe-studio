//! Streaming platforms with accounts, and what a stream is about (ACC-06).

use std::{collections::BTreeMap, path::PathBuf};

use serde::{Deserialize, Deserializer, Serialize, de::Error};

use crate::Service;

/// A platform that the app can sign in to (ACC-01).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Platform {
    Twitch,
    YouTube,
    Kick,
    Restream,
}

impl Platform {
    pub const ALL: [Self; 4] = [Self::Twitch, Self::YouTube, Self::Kick, Self::Restream];

    pub fn name(self) -> &'static str {
        match self {
            Self::Twitch => "Twitch",
            Self::YouTube => "YouTube",
            Self::Kick => "Kick",
            Self::Restream => "Restream",
        }
    }

    /// As in JSON.
    pub fn code(self) -> &'static str {
        match self {
            Self::Twitch => "twitch",
            Self::YouTube => "youtube",
            Self::Kick => "kick",
            Self::Restream => "restream",
        }
    }

    pub fn service(self) -> Service {
        match self {
            Self::Twitch => Service::Twitch,
            Self::YouTube => Service::YouTube,
            Self::Kick => Service::Kick,
            Self::Restream => Service::Restream,
        }
    }

    pub fn of_service(service: Service) -> Option<Self> {
        match service {
            Service::Twitch => Some(Self::Twitch),
            Service::YouTube => Some(Self::YouTube),
            Service::Kick => Some(Self::Kick),
            Service::Restream => Some(Self::Restream),
            _ => None,
        }
    }
}

/// A category, or game, of one platform.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Category {
    pub id: String,
    pub name: String,
}

/// Who can watch on YouTube.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Privacy {
    #[default]
    Public,
    Unlisted,
    Private,
}

/// One form for all platforms. Each gets only the fields that it knows, and an
/// empty field changes nothing there.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct StreamDetails {
    pub title: String,
    pub description: String,
    pub tags: Vec<String>,
    /// Such as `en`.
    pub language: String,
    pub privacy: Privacy,
    pub made_for_children: bool,
    pub picture: Option<PathBuf>,
    /// YouTube has no games for apps, only broad categories such as Gaming.
    pub youtube_category: Option<Category>,
    pub twitch_category: Option<Category>,
    pub kick_category: Option<Category>,
    /// Titles of single channels at Restream, by their number there.
    #[serde(deserialize_with = "by_number")]
    pub restream_titles: BTreeMap<u64, String>,
}

/// JSON has only texts as keys. Inside an enum with a tag, as commands are, serde
/// does not make numbers of them.
fn by_number<'de, D: Deserializer<'de>>(from: D) -> Result<BTreeMap<u64, String>, D::Error> {
    BTreeMap::<String, String>::deserialize(from)?
        .into_iter()
        .map(|(id, title)| Ok((id.parse().map_err(D::Error::custom)?, title)))
        .collect()
}

impl StreamDetails {
    /// The longest title that every platform accepts.
    pub const TITLE: usize = 100;
    pub const DESCRIPTION: usize = 5000;

    /// Without what no platform accepts.
    pub fn checked(mut self) -> Self {
        let clean = |text: &str, longest: usize| -> String {
            let signs = text.chars().filter(|sign| !matches!(sign, '<' | '>'));
            let text: String = signs.collect();
            text.trim().chars().take(longest).collect()
        };
        self.title = clean(&self.title, Self::TITLE);
        // YouTube counts bytes here.
        self.description = clean(&self.description, Self::DESCRIPTION);
        while self.description.len() > Self::DESCRIPTION {
            self.description.pop();
        }
        for tag in &mut self.tags {
            *tag = clean(tag.trim_start_matches('#'), 25);
        }
        let mut seen = Vec::new();
        self.tags.retain(|tag| {
            let is_new = !tag.is_empty() && !seen.contains(tag);
            seen.push(tag.clone());
            is_new
        });
        self.tags.truncate(10);
        for title in self.restream_titles.values_mut() {
            *title = clean(title, Self::TITLE);
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleans_the_details() {
        let details = StreamDetails {
            title: format!(" <b>{} ", "ü".repeat(200)),
            description: "ü".repeat(5000),
            tags: ["#Rust", "Rust", "", "two words"].map(Into::into).into(),
            ..StreamDetails::default()
        }
        .checked();
        assert_eq!(details.title.chars().count(), StreamDetails::TITLE);
        assert!(details.title.starts_with("büü"));
        assert_eq!(details.description.len(), StreamDetails::DESCRIPTION);
        assert_eq!(details.tags, ["Rust", "two words"]);
    }
}
