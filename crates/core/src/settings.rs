use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
    path::PathBuf,
};

use serde::{Deserialize, Serialize};

use crate::{AppAction, Layout, Platform, Shortcut, StreamDetails, WebPage};

/// Which layouts go out (ORI-01).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OutputMode {
    #[default]
    Horizontal,
    Vertical,
    Both,
}

impl OutputMode {
    pub fn includes(self, layout: Layout) -> bool {
        match self {
            Self::Both => true,
            Self::Horizontal => layout == Layout::Horizontal,
            Self::Vertical => layout == Layout::Vertical,
        }
    }
}

/// How video is encoded.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Encoder {
    /// The best hardware encoder found, otherwise x264 (LOW-01).
    #[default]
    Auto,
    Nvenc,
    Amf,
    Qsv,
    VideoToolbox,
    X264,
}

/// How good a recording is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RecordingQuality {
    /// The same pictures as the stream.
    #[default]
    Stream,
    /// These have a steady quality, and use as much space as that needs.
    High,
    Highest,
}

/// The format of the pictures in a recording. Streams always use H.264.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Codec {
    /// Plays everywhere.
    #[default]
    H264,
    /// Smaller files. Not every computer can make them.
    Hevc,
    Av1,
}

/// Where a stream goes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Service {
    #[default]
    YouTube,
    Twitch,
    Kick,
    Restream,
    /// The secret WHIP address is kept in place of a stream key (ACC-04).
    RestreamWhip,
    Facebook,
    Instagram,
    Custom,
}

impl Service {
    /// The ingest server, unless the user has to enter it.
    pub fn server(self) -> Option<&'static str> {
        match self {
            Self::YouTube => Some("rtmps://a.rtmps.youtube.com:443/live2"),
            Self::Twitch => Some("rtmp://live.twitch.tv/app"),
            Self::Facebook => Some("rtmps://live-api-s.facebook.com:443/rtmp/"),
            Self::Restream => Some("rtmp://live.restream.io/live"),
            // Kick and Instagram show it beside the key.
            Self::Kick | Self::Instagram | Self::RestreamWhip | Self::Custom => None,
        }
    }
}

/// How a stream reaches its server.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Protocol {
    /// RTMP or RTMPS (OUT-04).
    Rtmp,
    /// SRT or RIST (OUT-07).
    MpegTs,
    /// WebRTC (OUT-07).
    Whip,
}

impl Protocol {
    /// `None` for an address that this app cannot stream to.
    pub fn of_server(server: &str) -> Option<Self> {
        let (scheme, address) = server.split_once("://")?;
        if address.is_empty() {
            return None;
        }
        match scheme.to_ascii_lowercase().as_str() {
            "rtmp" | "rtmps" => Some(Self::Rtmp),
            "srt" | "rist" => Some(Self::MpegTs),
            "https" | "http" => Some(Self::Whip),
            _ => None,
        }
    }

    /// Whether the server always asks for a key. Others can have it in their
    /// address or need none.
    pub fn needs_key(self) -> bool {
        self == Self::Rtmp
    }
}

/// One place that a layout is streamed to (ORI-09, OUT-08). The stream key is
/// kept in the OS credential store and is never part of this.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Destination {
    pub id: u64,
    pub name: String,
    pub layout: Layout,
    pub service: Service,
    /// Used when `service` has none.
    #[serde(default)]
    pub custom_server: String,
    /// Whether Go Live starts it.
    pub enabled: bool,
    /// Whether the account gives the server and the key, instead of the user
    /// (ACC-01).
    #[serde(default)]
    pub account: bool,
    /// The ID of its second stream, with the other layout, see
    /// [`Settings::streams`] (ORI-10).
    #[serde(default)]
    pub second_id: Option<u64>,
}

impl Destination {
    fn second(&self) -> Option<Self> {
        // YouTube needs two keys, which only an account gives. Restream takes both
        // with one key. The others show one stream of a channel.
        let is_possible =
            self.platform() == Some(Platform::YouTube) || self.service == Service::Restream;
        let id = self.second_id.filter(|_| is_possible)?;
        Some(Self {
            id,
            layout: self.layout.other(),
            second_id: None,
            ..self.clone()
        })
    }

    pub fn server(&self) -> &str {
        self.service.server().unwrap_or(&self.custom_server)
    }

    /// The platform whose account gives the server and the key.
    pub fn platform(&self) -> Option<Platform> {
        Platform::of_service(self.service).filter(|_| self.account)
    }

    /// `None` when the server address is missing or not right.
    pub fn protocol(&self) -> Option<Protocol> {
        if self.service == Service::RestreamWhip {
            return Some(Protocol::Whip);
        }
        if self.platform().is_some() {
            return Some(Protocol::Rtmp);
        }
        Protocol::of_server(self.server())
    }
}

/// The quality of one layout, for its recording and all its streams.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct OutputSettings {
    /// Height of the horizontal output or width of the vertical one, such as
    /// 1080 for both 1920x1080 and 1080x1920.
    pub quality: u32,
    pub bitrate_kbps: u32,
}

impl Default for OutputSettings {
    fn default() -> Self {
        Self {
            quality: 1080,
            bitrate_kbps: 6000,
        }
    }
}

impl OutputSettings {
    pub const QUALITIES: [u32; 3] = [1080, 720, 480];

    /// The output size in pixels.
    pub fn size(&self, layout: Layout) -> (u32, u32) {
        // `libobs` needs widths that are a multiple of four.
        let long = self.quality * 16 / 9 / 4 * 4;
        match layout {
            Layout::Horizontal => (long, self.quality),
            Layout::Vertical => (self.quality, long),
        }
    }
}

/// A profile (UX-03).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub mode: OutputMode,
    pub fps: u32,
    pub encoder: Encoder,
    /// Spends less time on each frame, at a small loss of quality (LOW-02).
    pub low_end: bool,
    pub audio_bitrate_kbps: u32,
    pub horizontal: OutputSettings,
    pub vertical: OutputSettings,
    pub destinations: Vec<Destination>,
    /// `None` means the user's video folder.
    pub recording_folder: Option<PathBuf>,
    /// The length of the replay in seconds. Zero turns it off (OUT-05).
    pub replay_seconds: u32,
    /// Encodes recordings apart from streams, so that they can pause while live.
    pub separate_recording: bool,
    pub recording_quality: RecordingQuality,
    pub recording_codec: Codec,
    /// Records the sound without any loss. Streams stay as they are.
    pub lossless_audio: bool,
    /// Starts a new recording file after this time. Zero keeps one file (OUT-09).
    pub split_minutes: u32,
    /// How much later viewers see the stream (OUT-12).
    pub delay_seconds: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            mode: OutputMode::default(),
            fps: 60,
            encoder: Encoder::default(),
            low_end: false,
            audio_bitrate_kbps: 160,
            horizontal: OutputSettings::default(),
            vertical: OutputSettings::default(),
            destinations: Vec::new(),
            recording_folder: None,
            replay_seconds: 0,
            separate_recording: false,
            recording_quality: RecordingQuality::default(),
            recording_codec: Codec::default(),
            lossless_audio: false,
            split_minutes: 0,
            delay_seconds: 0,
        }
    }
}

impl Settings {
    pub const FRAME_RATES: [u32; 2] = [60, 30];

    pub fn output(&self, layout: Layout) -> &OutputSettings {
        match layout {
            Layout::Horizontal => &self.horizontal,
            Layout::Vertical => &self.vertical,
        }
    }

    /// Whether recordings need their own encoder.
    pub fn separates_recordings(&self) -> bool {
        self.separate_recording
            || self.recording_quality != RecordingQuality::Stream
            || self.recording_codec != Codec::H264
    }

    pub fn layouts(&self) -> impl Iterator<Item = Layout> + use<> {
        let mode = self.mode;
        Layout::ALL
            .into_iter()
            .filter(move |&layout| mode.includes(layout))
    }

    /// The channels, with one entry for each layout of those that stream both.
    pub fn streams(&self) -> impl Iterator<Item = Destination> + '_ {
        let channels = self.destinations.iter();
        channels.flat_map(|channel| {
            [Some(channel.clone()), channel.second()]
                .into_iter()
                .flatten()
        })
    }

    pub fn stream(&self, id: u64) -> Option<Destination> {
        self.streams().find(|stream| stream.id == id)
    }

    /// The channel that a stream belongs to. Both of its streams have its stream key
    /// and, at Restream, its scheduled stream.
    pub fn channel_of(&self, stream: u64) -> Option<&Destination> {
        let mut channels = self.destinations.iter();
        channels.find(|channel| channel.id == stream || channel.second_id == Some(stream))
    }

    /// Where a stream goes, when the channel goes to `server`. Restream tells the
    /// layouts apart by the end of the address, as its plugin for OBS shows:
    /// <https://github.com/restreamio/obs-vertical-canvas> (ORI-10).
    pub fn server_of(&self, stream: u64, server: &str) -> String {
        let is_dual = self.mode == OutputMode::Both
            && self.channel_of(stream).is_some_and(|channel| {
                channel.service == Service::Restream && channel.second().is_some()
            });
        match (self.stream(stream), server.rsplit_once('/')) {
            (Some(entry), Some((start, _))) if is_dual => match entry.layout {
                Layout::Horizontal => format!("{start}/horizontal"),
                Layout::Vertical => format!("{start}/vertical"),
            },
            _ => server.into(),
        }
    }

    /// Makes a channel go live with the account of its platform, and returns its
    /// ID. Without a channel, it adds one with `new_id`. `None` when the channel
    /// is not there or belongs to another platform (ACC-05).
    pub fn use_account(
        &mut self,
        platform: Platform,
        channel: Option<u64>,
        new_id: u64,
    ) -> Option<u64> {
        let Some(id) = channel else {
            self.destinations.push(Destination {
                id: new_id,
                name: platform.name().into(),
                layout: self.layouts().next()?,
                service: platform.service(),
                custom_server: String::new(),
                enabled: true,
                account: true,
                second_id: None,
            });
            return Some(new_id);
        };
        let channel = self.destinations.iter_mut().find(|entry| {
            (entry.id == id || entry.second_id == Some(id)) && entry.service == platform.service()
        })?;
        channel.account = true;
        channel.enabled = true;
        Some(id)
    }

    /// Checks values that the interface does not already limit.
    pub fn validate(&self) -> Result<(), SettingsError> {
        if !Self::FRAME_RATES.contains(&self.fps) {
            return Err(SettingsError::FrameRate);
        }
        if !(64..=320).contains(&self.audio_bitrate_kbps) {
            return Err(SettingsError::AudioBitrate);
        }
        if self.replay_seconds > 600 {
            return Err(SettingsError::Replay);
        }
        if self.split_minutes > 24 * 60 {
            return Err(SettingsError::Split);
        }
        if self.delay_seconds > 15 * 60 {
            return Err(SettingsError::Delay);
        }
        if self.destinations.iter().any(|d| d.protocol().is_none()) {
            return Err(SettingsError::Server);
        }
        for layout in Layout::ALL {
            let output = self.output(layout);
            if !OutputSettings::QUALITIES.contains(&output.quality) {
                return Err(SettingsError::Quality);
            }
            if !(500..=51_000).contains(&output.bitrate_kbps) {
                return Err(SettingsError::VideoBitrate);
            }
        }
        Ok(())
    }
}

/// What the app remembers that belongs to no profile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub collection: String,
    pub profile: String,
    /// Whether the first-run setup was finished or skipped (UX-01).
    pub setup_done: bool,
    /// Whether to look for a new version at each start (UX-12).
    pub look_for_updates: bool,
    pub hotkeys: BTreeMap<AppAction, Shortcut>,
    /// Whether the previews are off, to save work (LOW-05).
    pub previews_paused: bool,
    /// Whether the mouse changes nothing in the previews.
    pub previews_locked: bool,
    /// Plugins that do not load (PLG-04).
    pub plugins_off: BTreeSet<String>,
    /// Whether to load no plugins at all (PLG-05).
    pub safe_mode: bool,
    /// The number of the graphics card that draws and captures (LOW-03).
    pub gpu: u32,
    pub look: Look,
    /// Whether Studio Mode is on (VID-04).
    pub studio: bool,
    /// Whether the window is small, with only the most important parts (UI-15).
    pub compact: bool,
    pub panels: Panels,
    /// Where the window and the docks are, as Qt describes it.
    pub window: String,
    /// Chats and other web pages in docks.
    pub pages: Vec<WebPage>,
    pub last_page_id: u32,
    /// The names of the accounts that are signed in. Their tokens are in the
    /// credential store.
    pub accounts: BTreeMap<Platform, String>,
    /// The apps that the user registered at the platforms. Their secrets are in the
    /// credential store too.
    pub client_ids: BTreeMap<Platform, String>,
    /// What the next streams are about.
    pub details: StreamDetails,
    /// The platforms that do not have the last changes of it yet.
    pub unsent: BTreeSet<Platform>,
}

/// The sizes of the panels that the user chose, or 0 for the usual ones (UI-08).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Panels {
    pub left: u32,
    pub right: u32,
    pub scenes: u32,
    pub mixer: u32,
}

/// Which colours the window has (UI-07).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    /// Follows the system.
    System,
    #[default]
    Dark,
    Light,
}

/// How the window looks (UI-07).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Look {
    pub theme: Theme,
    pub text_percent: u32,
}

impl Look {
    /// The text sizes that every screen has room for.
    pub fn checked(self) -> Self {
        Self {
            text_percent: self.text_percent.clamp(100, 150),
            ..self
        }
    }
}

impl Default for Look {
    fn default() -> Self {
        Self {
            theme: Theme::default(),
            text_percent: 100,
        }
    }
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            collection: "Default".into(),
            profile: "Default".into(),
            setup_done: false,
            look_for_updates: true,
            hotkeys: BTreeMap::new(),
            previews_paused: false,
            previews_locked: false,
            plugins_off: BTreeSet::new(),
            safe_mode: false,
            gpu: 0,
            look: Look::default(),
            studio: false,
            compact: false,
            panels: Panels::default(),
            window: String::new(),
            pages: Vec::new(),
            last_page_id: 0,
            accounts: BTreeMap::new(),
            client_ids: BTreeMap::new(),
            details: StreamDetails::default(),
            unsent: BTreeSet::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsError {
    FrameRate,
    AudioBitrate,
    Quality,
    VideoBitrate,
    Server,
    Replay,
    Split,
    Delay,
}

impl fmt::Display for SettingsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::FrameRate => "Choose 30 or 60 frames per second.",
            Self::AudioBitrate => "Choose an audio bitrate from 64 to 320 kbps.",
            Self::Quality => "Choose 1080p, 720p or 480p.",
            Self::VideoBitrate => "Choose a video bitrate from 500 to 51000 kbps.",
            Self::Replay => "Choose a replay of up to 10 minutes.",
            Self::Split => "Choose a new recording file after 24 hours or less.",
            Self::Server => {
                "Enter a server address that starts with rtmp://, rtmps://, srt://, rist:// or, \
                 for WebRTC, https://."
            }
            Self::Delay => "Choose a stream delay of up to 15 minutes.",
        })
    }
}

impl std::error::Error for SettingsError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn output_sizes_match_the_orientation() {
        let mut output = OutputSettings::default();
        assert_eq!(output.size(Layout::Horizontal), (1920, 1080));
        assert_eq!(output.size(Layout::Vertical), (1080, 1920));
        output.quality = 480;
        assert_eq!(output.size(Layout::Horizontal), (852, 480));
    }

    #[test]
    fn mode_selects_layouts() {
        let mut settings = Settings::default();
        assert_eq!(settings.layouts().collect::<Vec<_>>(), [Layout::Horizontal]);
        settings.mode = OutputMode::Both;
        assert_eq!(settings.layouts().collect::<Vec<_>>(), Layout::ALL);
    }

    #[test]
    fn a_channel_can_change_to_the_account() {
        let mut settings = Settings {
            mode: OutputMode::Vertical,
            ..Settings::default()
        };
        let youtube = Platform::YouTube;
        assert_eq!(settings.use_account(youtube, Some(5), 7), None);
        assert_eq!(settings.use_account(youtube, None, 7), Some(7));
        assert_eq!(settings.destinations[0].platform(), Some(youtube));
        assert_eq!(settings.destinations[0].layout, Layout::Vertical);

        // One with a stream key that is switched off.
        settings.destinations[0].account = false;
        settings.destinations[0].enabled = false;
        assert_eq!(settings.use_account(Platform::Twitch, Some(7), 8), None);
        assert_eq!(settings.destinations[0].platform(), None);
        assert_eq!(settings.use_account(youtube, Some(7), 8), Some(7));
        assert_eq!(settings.destinations.len(), 1);
        assert_eq!(settings.destinations[0].platform(), Some(youtube));
        assert!(settings.destinations[0].enabled);
    }

    #[test]
    fn a_youtube_channel_can_stream_both_layouts() {
        let mut settings = Settings::default();
        settings.use_account(Platform::YouTube, None, 7);
        settings.destinations[0].second_id = Some(8);
        let streams: Vec<_> = settings.streams().map(|s| (s.id, s.layout)).collect();
        assert_eq!(streams, [(7, Layout::Horizontal), (8, Layout::Vertical)]);
        assert_eq!(
            settings.stream(8).unwrap().platform(),
            Some(Platform::YouTube)
        );
        assert_eq!(settings.use_account(Platform::YouTube, Some(8), 9), Some(8));
        assert_eq!(settings.destinations.len(), 1);

        // One stream key is not enough for two streams.
        settings.destinations[0].account = false;
        assert_eq!(settings.streams().count(), 1);
        settings.destinations[0].account = true;
        settings.destinations[0].service = Service::Twitch;
        assert_eq!(settings.streams().count(), 1);
    }

    #[test]
    fn restream_gets_both_layouts_with_one_key() {
        let mut settings = Settings::default();
        settings.use_account(Platform::Restream, None, 7);
        settings.destinations[0].account = false;
        settings.destinations[0].second_id = Some(8);
        assert_eq!(settings.streams().count(), 2);
        assert_eq!(settings.channel_of(8).unwrap().id, 7);
        let server = Service::Restream.server().unwrap();
        // Without the other one, it stays a normal stream.
        assert_eq!(settings.server_of(7, server), server);
        settings.mode = OutputMode::Both;
        let servers = [7, 8].map(|id| settings.server_of(id, server));
        assert_eq!(
            servers,
            [
                "rtmp://live.restream.io/horizontal",
                "rtmp://live.restream.io/vertical"
            ]
        );
        settings.destinations[0].second_id = None;
        assert_eq!(settings.server_of(7, server), server);
    }

    #[test]
    fn rejects_out_of_range_values() {
        let mut settings = Settings::default();
        assert_eq!(settings.validate(), Ok(()));
        settings.vertical.bitrate_kbps = 1;
        assert_eq!(settings.validate(), Err(SettingsError::VideoBitrate));

        let mut settings = Settings::default();
        settings.destinations.push(Destination {
            id: 1,
            name: "Mine".into(),
            layout: Layout::Vertical,
            service: Service::Custom,
            custom_server: "ftp://example.com".into(),
            enabled: true,
            account: false,
            second_id: None,
        });
        assert_eq!(settings.validate(), Err(SettingsError::Server));
        for (server, protocol) in [
            ("rtmp://example.com/live", Protocol::Rtmp),
            ("srt://example.com:9000?mode=caller", Protocol::MpegTs),
            ("https://example.com/whip", Protocol::Whip),
        ] {
            settings.destinations[0].custom_server = server.into();
            assert_eq!(settings.validate(), Ok(()));
            assert_eq!(settings.destinations[0].protocol(), Some(protocol));
        }
    }
}
