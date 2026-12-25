//! Reads profiles of OBS Studio (UX-04). The caller reads the files, so nothing
//! here knows where they are.

use std::{
    collections::{BTreeMap, HashMap},
    path::PathBuf,
};

use serde::Deserialize;

use crate::{
    Destination, Encoder, Layout, OutputMode, OutputSettings, Protocol, Service, Settings,
};

/// The outcome of [`import_obs_profile`]. It has no `Debug`, because the stream
/// key must never reach a log.
pub struct ProfileImport {
    /// Empty if the profile does not tell.
    pub name: String,
    pub settings: Settings,
    /// The stream key of the only destination. Empty if there is none.
    pub key: String,
    /// What differs from OBS, in words for the user.
    pub notes: Vec<String>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct ServiceFile {
    r#type: String,
    settings: ServiceSettings,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct ServiceSettings {
    service: String,
    server: String,
    key: String,
    /// The key of a WebRTC service.
    bearer_token: String,
    use_auth: bool,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct EncoderFile {
    bitrate: Option<u32>,
}

/// Reads `basic.ini`, and `service.json` and `streamEncoder.json` beside it if
/// they are there. `id` is for the destination.
pub fn import_obs_profile(
    ini: &str,
    service: Option<&str>,
    encoder: Option<&str>,
    id: u64,
) -> ProfileImport {
    let ini = Ini::parse(ini);
    let mut notes = Vec::new();
    let mut settings = Settings::default();
    let advanced = ini.text("Output", "Mode") == Some("Advanced");
    let section = if advanced { "AdvOut" } else { "SimpleOutput" };

    let width: Option<u32> = ini.number("Video", "OutputCX");
    let height: Option<u32> = ini.number("Video", "OutputCY");
    let mut layout = Layout::Horizontal;
    let mut output = OutputSettings::default();
    if let (Some(width), Some(height)) = (width, height) {
        if height > width {
            layout = Layout::Vertical;
            settings.mode = OutputMode::Vertical;
        }
        let wanted = width.min(height);
        output.quality = OutputSettings::QUALITIES
            .into_iter()
            .min_by_key(|quality| quality.abs_diff(wanted))
            .expect("there are qualities");
        if output.size(layout) != (width, height) {
            notes.push(format!(
                "The picture size is {}p instead of {width}x{height}.",
                output.quality
            ));
        }
    }
    let bitrate = if advanced {
        encoder
            .and_then(|json| serde_json::from_str::<EncoderFile>(json).ok())
            .and_then(|file| file.bitrate)
    } else {
        ini.number(section, "VBitrate")
    };
    if let Some(bitrate) = bitrate {
        output.bitrate_kbps = bitrate.clamp(500, 51_000);
    }
    match layout {
        Layout::Horizontal => settings.horizontal = output,
        Layout::Vertical => settings.vertical = output,
    }

    let fps = ini.fps();
    settings.fps = if fps > 45.0 { 60 } else { 30 };
    // 59.94 and 29.97 are close enough to need no explanation.
    if (fps - settings.fps as f32).abs() > 0.5 {
        notes.push(format!(
            "The frame rate is {} instead of {fps}.",
            settings.fps
        ));
    }

    let kind = if advanced { "Encoder" } else { "StreamEncoder" };
    settings.encoder = ini
        .text(section, kind)
        .map_or(Encoder::Auto, encoder_of_name);
    let audio = if advanced {
        "Track1Bitrate"
    } else {
        "ABitrate"
    };
    if let Some(bitrate) = ini.number::<u32>(section, audio) {
        settings.audio_bitrate_kbps = bitrate.clamp(64, 320);
    }
    let folder = if advanced { "RecFilePath" } else { "FilePath" };
    settings.recording_folder = ini
        .text(section, folder)
        .filter(|folder| !folder.is_empty())
        .map(PathBuf::from);
    if ini.text(section, "RecRB") == Some("true") {
        let seconds: u32 = ini.number(section, "RecRBTime").unwrap_or(20);
        settings.replay_seconds = seconds.min(600);
    }

    let file = service.and_then(|json| serde_json::from_str::<ServiceFile>(json).ok());
    let mut key = String::new();
    if let Some(file) = file
        && !(file.settings.service.is_empty() && file.settings.server.is_empty())
    {
        match destination(&file, layout, id) {
            Some(destination) => {
                settings.destinations.push(destination);
                key = file.settings.key + &file.settings.bearer_token;
            }
            None => notes.push("Your channel could not come along. Add it in Settings.".into()),
        }
    }

    ProfileImport {
        name: ini.text("General", "Name").unwrap_or_default().into(),
        settings,
        key,
        notes,
    }
}

/// `None` for a service that this app cannot stream to.
fn destination(file: &ServiceFile, layout: Layout, id: u64) -> Option<Destination> {
    let ServiceSettings {
        service: name,
        server,
        use_auth,
        ..
    } = &file.settings;
    let known = Protocol::of_server(server).is_some();
    let custom = matches!(file.r#type.as_str(), "rtmp_custom" | "whip_custom");
    let service = match name.as_str() {
        "Twitch" if !custom => Service::Twitch,
        "Facebook Live" if !custom => Service::Facebook,
        // The HLS variant uses the same stream key.
        name if !custom && name.starts_with("YouTube") => Service::YouTube,
        // There is no place for a user name and password.
        _ if known && !(custom && *use_auth) => Service::Custom,
        _ => return None,
    };
    Some(Destination {
        id,
        name: match service {
            Service::YouTube => "YouTube".into(),
            _ if custom || name.is_empty() => "My channel".into(),
            _ => name.clone(),
        },
        layout,
        service,
        custom_server: if service == Service::Custom {
            server.clone()
        } else {
            String::new()
        },
        enabled: true,
        account: false,
        second_id: None,
    })
}

/// Matches the short names of the simple mode and the encoder IDs of the
/// advanced mode.
fn encoder_of_name(name: &str) -> Encoder {
    let kinds = [
        ("x264", Encoder::X264),
        ("nvenc", Encoder::Nvenc),
        ("qsv", Encoder::Qsv),
        ("amd", Encoder::Amf),
        ("amf", Encoder::Amf),
        ("apple", Encoder::VideoToolbox),
    ];
    kinds
        .into_iter()
        .find(|(part, _)| name.contains(part))
        .map_or(Encoder::Auto, |(_, encoder)| encoder)
}

/// A settings file as `libobs` writes it (`util/config-file.c`).
struct Ini<'a>(HashMap<&'a str, BTreeMap<&'a str, String>>);

impl<'a> Ini<'a> {
    fn parse(text: &'a str) -> Self {
        let mut sections: HashMap<_, BTreeMap<_, _>> = HashMap::new();
        let mut section = "";
        for line in text.trim_start_matches('\u{feff}').lines() {
            let line = line.trim();
            if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
                section = name;
            } else if let Some((name, value)) = line.split_once('=')
                && !line.starts_with('#')
            {
                sections
                    .entry(section)
                    .or_default()
                    .insert(name.trim(), unescape(value.trim()));
            }
        }
        Self(sections)
    }

    fn text(&self, section: &str, name: &str) -> Option<&str> {
        Some(self.0.get(section)?.get(name)?)
    }

    fn number<T: std::str::FromStr>(&self, section: &str, name: &str) -> Option<T> {
        self.text(section, name)?.parse().ok()
    }

    fn fps(&self) -> f32 {
        let fps = match self.text("Video", "FPSType") {
            Some("1") => self.number("Video", "FPSInt"),
            Some("2") => self
                .number::<f32>("Video", "FPSNum")
                .zip(self.number::<f32>("Video", "FPSDen"))
                .map(|(num, den)| num / den),
            // Such as "60", "59.94" and "24 NTSC".
            _ => self
                .text("Video", "FPSCommon")
                .and_then(|fps| fps.split(' ').next()?.parse().ok()),
        };
        fps.filter(|fps| fps.is_finite()).unwrap_or(30.0)
    }
}

fn unescape(value: &str) -> String {
    let mut result = String::with_capacity(value.len());
    let mut chars = value.chars().peekable();
    while let Some(c) = chars.next() {
        let escaped = match chars.peek() {
            Some('\\') if c == '\\' => Some('\\'),
            Some('n') if c == '\\' => Some('\n'),
            Some('r') if c == '\\' => Some('\r'),
            _ => None,
        };
        if escaped.is_some() {
            chars.next();
        }
        result.push(escaped.unwrap_or(c));
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_simple_profile() {
        let ini = "\u{feff}[General]\r\nName=Gaming\r\n\r\n[Output]\r\nMode=Simple\r\n\r\n\
            [Video]\r\nBaseCX=1920\r\nBaseCY=1080\r\nOutputCX=1280\r\nOutputCY=720\r\n\
            FPSCommon=59.94\r\n\r\n[SimpleOutput]\r\nFilePath=D:\\\\Videos\\\\new\r\n\
            VBitrate=4500\r\nABitrate=128\r\nStreamEncoder=nvenc\r\nRecRB=true\r\n\
            RecRBTime=30\r\n";
        let service = r#"{"type":"rtmp_common","settings":{"service":"Twitch",
            "server":"auto","key":"test-key","bwtest":false}}"#;
        let import = import_obs_profile(ini, Some(service), None, 7);
        assert_eq!(import.name, "Gaming");
        assert!(import.notes.is_empty(), "{:?}", import.notes);
        assert!(import.key == "test-key");

        let settings = import.settings;
        assert_eq!(settings.validate(), Ok(()));
        assert_eq!(settings.fps, 60);
        assert_eq!(settings.horizontal.quality, 720);
        assert_eq!(settings.horizontal.bitrate_kbps, 4500);
        assert_eq!(settings.audio_bitrate_kbps, 128);
        assert_eq!(settings.encoder, Encoder::Nvenc);
        assert_eq!(settings.replay_seconds, 30);
        assert_eq!(settings.recording_folder, Some(r"D:\Videos\new".into()));
        assert_eq!(settings.destinations.len(), 1);
        assert_eq!(settings.destinations[0].id, 7);
        assert_eq!(settings.destinations[0].service, Service::Twitch);
        // Settings are saved to a file and must not hold the key.
        assert!(!format!("{settings:?}").contains("test-key"));
    }

    #[test]
    fn reads_an_advanced_vertical_profile() {
        let ini = "[Output]\nMode=Advanced\n[Video]\nOutputCX=1080\nOutputCY=1920\n\
            FPSType=1\nFPSInt=120\n[SimpleOutput]\nVBitrate=1000\nRecRB=true\n\
            [AdvOut]\nEncoder=obs_qsv11_v2\nTrack1Bitrate=192\n";
        let service = r#"{"type":"rtmp_custom","settings":{
            "server":"rtmp://localhost/live","key":"k"}}"#;
        let import = import_obs_profile(ini, Some(service), Some(r#"{"bitrate":8000}"#), 1);
        let settings = import.settings;
        assert_eq!(settings.validate(), Ok(()));
        assert_eq!(settings.mode, OutputMode::Vertical);
        assert_eq!(settings.vertical.bitrate_kbps, 8000);
        assert_eq!(settings.encoder, Encoder::Qsv);
        assert_eq!(settings.audio_bitrate_kbps, 192);
        assert_eq!(settings.replay_seconds, 0);
        assert_eq!(settings.destinations[0].layout, Layout::Vertical);
        assert_eq!(settings.destinations[0].server(), "rtmp://localhost/live");
        assert_eq!(import.notes, ["The frame rate is 60 instead of 120."]);
    }

    #[test]
    fn reads_a_webrtc_channel() {
        let service = r#"{"type":"whip_custom","settings":{
            "server":"https://example.com/whip","bearer_token":"t"}}"#;
        let import = import_obs_profile("", Some(service), None, 1);
        let destination = &import.settings.destinations[0];
        assert_eq!(destination.server(), "https://example.com/whip");
        assert!(import.key == "t");
        assert!(import.notes.is_empty());
    }

    #[test]
    fn explains_a_channel_that_cannot_come_along() {
        let services = [
            r#"{"type":"rtmp_custom","settings":{"server":"ftp://example.com"}}"#,
            r#"{"type":"rtmp_custom","settings":{"server":"rtmp://a.b","use_auth":true}}"#,
        ];
        for service in services {
            let import = import_obs_profile("", Some(service), None, 1);
            assert!(import.settings.destinations.is_empty());
            assert!(import.key.is_empty());
            assert_eq!(import.notes.len(), 1);
        }
        // An OBS without a channel, and damaged files.
        for service in [r#"{"type":"rtmp_common","settings":{}}"#, "{"] {
            assert!(
                import_obs_profile("[", Some(service), None, 1)
                    .notes
                    .is_empty()
            );
        }
    }
}
