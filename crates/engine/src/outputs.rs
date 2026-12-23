use std::{
    collections::BTreeMap,
    fmt, fs,
    path::{Path, PathBuf},
    sync::mpsc::{Receiver, Sender, channel},
};

use obs::{AudioEncoder, Canvas, Data, Obs, Output, OutputEvent, StopReason, VideoEncoder};
use obs_sys::obs_output_t;
use twinframe_core::{Destination, Encoder, Layout, Settings, Source};

use crate::EngineError;

const FILE_NAME: &str = "TwinFrame %CCYY-%MM-%DD %hh-%mm-%ss";
const X264: &str = "obs_x264";

/// Identifies something that can be started and stopped on its own (ORI-10).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OutputId {
    Recording(Layout),
    Replay(Layout),
    /// Goes nowhere.
    Test(Layout),
    /// A stream to the destination with this ID.
    Stream(u64),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OutputState {
    Starting,
    Running,
    /// The connection was lost and is being restored (OUT-06).
    Reconnecting,
    Stopping,
    /// Ended, with the problem if it was not asked for.
    Stopped(Option<String>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutputStatus {
    pub id: OutputId,
    pub state: OutputState,
    pub total_bytes: u64,
    pub dropped_frames: u32,
    pub total_frames: u32,
}

#[derive(Debug)]
pub(crate) struct Outputs {
    running: BTreeMap<OutputId, Running>,
    video: [Option<VideoEncoder>; 2],
    /// One for each track.
    audio: [Option<AudioEncoder>; Source::TRACKS as usize],
    /// Tells a new output apart from an earlier one with the same ID.
    next_token: u64,
    sender: Sender<(u64, OutputEvent)>,
    events: Receiver<(u64, OutputEvent)>,
}

#[derive(Debug)]
struct Running {
    token: u64,
    layout: Layout,
    state: OutputState,
    output: Output,
}

/// What [`Outputs::start`] needs besides the encoders.
struct Request<'a> {
    id: OutputId,
    layout: Layout,
    kind: &'a str,
    data: Data,
    /// The audio tracks, one bit each.
    tracks: u8,
    /// Server and stream key.
    server: Option<(&'a str, &'a str)>,
}

impl Default for Outputs {
    fn default() -> Self {
        let (sender, events) = channel();
        Self {
            running: BTreeMap::new(),
            video: [None, None],
            audio: Default::default(),
            next_token: 0,
            sender,
            events,
        }
    }
}

impl Outputs {
    pub(crate) fn any_running(&self) -> bool {
        !self.running.is_empty()
    }

    pub(crate) fn start_recording(
        &mut self,
        canvas: &Canvas,
        layout: Layout,
        settings: &Settings,
        folder: &Path,
        tracks: u8,
    ) -> Result<PathBuf, OutputError> {
        fs::create_dir_all(folder).map_err(|_| OutputError::Folder)?;
        let name = canvas
            .core()
            .dated_file_name(&format!("{FILE_NAME} {}", label(layout)), "mp4");
        let file = free_path(folder.join(name));
        let path = file.to_str().ok_or(OutputError::Folder)?;
        let request = Request {
            id: OutputId::Recording(layout),
            layout,
            kind: "mp4_output",
            data: Data::new().text("path", path),
            tracks,
            server: None,
        };
        self.start(canvas, settings, request)?;
        Ok(file)
    }

    pub(crate) fn start_replay(
        &mut self,
        canvas: &Canvas,
        layout: Layout,
        settings: &Settings,
        folder: &Path,
        seconds: u32,
        tracks: u8,
    ) -> Result<(), OutputError> {
        fs::create_dir_all(folder).map_err(|_| OutputError::Folder)?;
        let folder = folder.to_str().ok_or(OutputError::Folder)?;
        let data = Data::new()
            .text("directory", folder)
            .text("format", &format!("{FILE_NAME} {} replay", label(layout)))
            .text("extension", "mp4")
            .flag("allow_spaces", true)
            .int("max_time_sec", i64::from(seconds))
            .int("max_size_mb", 512);
        let request = Request {
            id: OutputId::Replay(layout),
            layout,
            kind: "replay_buffer",
            data,
            tracks,
            server: None,
        };
        self.start(canvas, settings, request)
    }

    pub(crate) fn start_test(
        &mut self,
        canvas: &Canvas,
        layout: Layout,
        settings: &Settings,
    ) -> Result<(), OutputError> {
        let request = Request {
            id: OutputId::Test(layout),
            layout,
            kind: "null_output",
            data: Data::new(),
            tracks: 1,
            server: None,
        };
        self.start(canvas, settings, request)
    }

    pub(crate) fn encoder_name(&self, layout: Layout) -> Option<&'static str> {
        let encoder = self.video[layout as usize].as_ref()?;
        let choice = CHOICES.iter().find(|&&c| is_kind(&encoder.kind(), c))?;
        Some(match choice {
            Encoder::Nvenc => "NVIDIA graphics card",
            Encoder::Amf => "AMD graphics card",
            Encoder::Qsv => "Intel graphics (Quick Sync)",
            Encoder::VideoToolbox => "Apple video encoder",
            Encoder::X264 | Encoder::Auto => "processor",
        })
    }

    pub(crate) fn save_replay(&self, layout: Layout) -> bool {
        self.running
            .get(&OutputId::Replay(layout))
            .is_some_and(|running| running.output.call("save"))
    }

    pub(crate) fn start_stream(
        &mut self,
        canvas: &Canvas,
        destination: &Destination,
        settings: &Settings,
        key: &str,
    ) -> Result<(), OutputError> {
        if key.trim().is_empty() {
            return Err(OutputError::NoKey);
        }
        // A lower bitrate would also reach everything that shares the encoder.
        let shares = |other: &Destination| other.layout == destination.layout && other.enabled;
        let alone = settings.destinations.iter().filter(|d| shares(d)).count() <= 1
            && !self.uses(destination.layout);
        let request = Request {
            id: OutputId::Stream(destination.id),
            layout: destination.layout,
            kind: "rtmp_output",
            data: Data::new().flag("dyn_bitrate", alone),
            tracks: 1,
            server: Some((destination.server(), key.trim())),
        };
        self.start(canvas, settings, request)
    }

    pub(crate) fn stop(&mut self, id: OutputId) {
        if let Some(running) = self.running.get_mut(&id)
            && running.state != OutputState::Stopping
        {
            running.state = OutputState::Stopping;
            running.output.stop();
        }
    }

    pub(crate) fn status(&self) -> impl Iterator<Item = OutputStatus> + '_ {
        self.running.iter().map(|(&id, running)| running.status(id))
    }

    pub(crate) fn pointer(&self, wanted: impl Fn(OutputId) -> bool) -> *mut obs_output_t {
        let running = self.running.iter().filter(|(id, _)| wanted(**id));
        running
            .min_by_key(|(_, running)| running.layout as usize)
            .map_or(std::ptr::null_mut(), |(_, running)| running.output.as_ptr())
    }

    pub(crate) fn poll(&mut self) -> Vec<OutputStatus> {
        let mut changed = Vec::new();
        while let Ok((token, event)) = self.events.try_recv() {
            let Some((&id, running)) = self.running.iter_mut().find(|(_, r)| r.token == token)
            else {
                continue;
            };
            match event {
                // It can still start while a stop waits.
                _ if running.state == OutputState::Stopping
                    && !matches!(event, OutputEvent::Stopped(_)) => {}
                OutputEvent::Started | OutputEvent::Reconnected => {
                    running.state = OutputState::Running;
                }
                OutputEvent::Reconnecting => running.state = OutputState::Reconnecting,
                OutputEvent::Stopped(reason) => {
                    let asked =
                        running.state == OutputState::Stopping || reason == StopReason::Requested;
                    let problem = (!asked).then(|| match running.output.last_error() {
                        Some(details) => format!("{reason} {details}"),
                        None => reason.to_string(),
                    });
                    running.state = OutputState::Stopped(problem);
                }
            }
            changed.push(running.status(id));
            if matches!(running.state, OutputState::Stopped(_)) {
                self.running.remove(&id);
                self.drop_idle_encoders();
            }
        }
        changed
    }

    fn uses(&self, layout: Layout) -> bool {
        self.running
            .values()
            .any(|running| running.layout == layout)
    }

    fn drop_idle_encoders(&mut self) {
        for layout in Layout::ALL {
            if !self.uses(layout) {
                self.video[layout as usize] = None;
            }
        }
        if self.running.is_empty() {
            self.audio = Default::default();
        }
    }

    fn start(
        &mut self,
        canvas: &Canvas,
        settings: &Settings,
        request: Request<'_>,
    ) -> Result<(), OutputError> {
        if self.running.contains_key(&request.id) {
            return Err(OutputError::AlreadyRunning);
        }
        self.next_token += 1;
        let result = self.try_start(canvas, settings, &request);
        if result.is_err() {
            self.drop_idle_encoders();
        }
        result
    }

    /// Everything of one layout shares a video encoder, and all layouts share the
    /// audio encoders, so nothing is encoded twice.
    fn try_start(
        &mut self,
        canvas: &Canvas,
        settings: &Settings,
        request: &Request<'_>,
    ) -> Result<(), OutputError> {
        let layout = request.layout;
        let core = canvas.core();
        let audio = (0..self.audio.len())
            .filter(|track| request.tracks & (1 << track) != 0)
            .map(|track| self.audio_encoder(core, settings, track))
            .collect::<Option<Vec<_>>>()
            .ok_or(OutputError::Encoder)?;

        let kinds = match self.video[layout as usize] {
            Some(_) => vec![None],
            None => encoder_order(settings.encoder, &core.encoder_kinds())
                .into_iter()
                .map(Some)
                .collect(),
        };
        let mut error = OutputError::Encoder;
        for kind in kinds {
            if let Some(kind) = kind {
                self.video[layout as usize] = video_encoder(canvas, layout, settings, &kind);
            }
            let Some(video) = &self.video[layout as usize] else {
                continue;
            };
            let mut output = Output::new(
                core,
                request.kind,
                &format!("{:?}", request.id),
                &request.data,
                self.next_token,
                self.sender.clone(),
            )
            .ok_or(OutputError::Unavailable)?;
            output.set_encoders(video, audio.clone());
            if let Some((server, key)) = request.server
                && !output.set_server(server, key)
            {
                return Err(OutputError::Unavailable);
            }
            if output.start() {
                self.running.insert(
                    request.id,
                    Running {
                        token: self.next_token,
                        layout,
                        state: OutputState::Starting,
                        output,
                    },
                );
                return Ok(());
            }
            error = OutputError::Start(output.last_error());
        }
        Err(error)
    }

    fn audio_encoder(
        &mut self,
        core: &Obs,
        settings: &Settings,
        track: usize,
    ) -> Option<AudioEncoder> {
        let encoder = &mut self.audio[track];
        if encoder.is_none() {
            let bitrate = i64::from(settings.audio_bitrate_kbps);
            let data = Data::new().int("bitrate", bitrate);
            let name = format!("Track {}", track + 1);
            *encoder = AudioEncoder::new(core, "ffmpeg_aac", &name, &data, track);
        }
        encoder.clone()
    }
}

impl Running {
    fn status(&self, id: OutputId) -> OutputStatus {
        let (dropped_frames, total_frames) = self.output.dropped_frames();
        OutputStatus {
            id,
            state: self.state.clone(),
            total_bytes: self.output.total_bytes(),
            dropped_frames,
            total_frames,
        }
    }
}

fn label(layout: Layout) -> &'static str {
    match layout {
        Layout::Horizontal => "Horizontal",
        Layout::Vertical => "Vertical",
    }
}

/// Adds a number if the file exists.
fn free_path(path: PathBuf) -> PathBuf {
    let numbered = |number: u32| {
        let stem = path.file_stem().unwrap_or_default().to_string_lossy();
        path.with_file_name(format!("{stem} ({number}).mp4"))
    };
    if !path.exists() {
        return path;
    }
    (2..)
        .map(numbered)
        .find(|path| !path.exists())
        .expect("a number is free")
}

fn video_encoder(
    canvas: &Canvas,
    layout: Layout,
    settings: &Settings,
    kind: &str,
) -> Option<VideoEncoder> {
    let output = settings.output(layout);
    // NVENC compares this in lower case, the others in upper case.
    let rate_control = if kind.contains("nvenc") { "cbr" } else { "CBR" };
    let data = Data::new()
        .text("rate_control", rate_control)
        .int("bitrate", i64::from(output.bitrate_kbps))
        // Streaming services ask for a key frame every two seconds.
        .int("keyint_sec", 2);
    let data = match kind {
        _ if !settings.low_end => data,
        "obs_nvenc_h264_tex" => data.text("preset", "p2").text("multipass", "disabled"),
        "obs_qsv11_v2" => data.text("target_usage", "TU7"),
        "h264_texture_amf" => data.text("preset", "speed"),
        X264 => data.text("preset", "ultrafast"),
        _ => data,
    };
    VideoEncoder::new(canvas, kind, &format!("{} video", label(layout)), &data)
}

/// The encoders of [`Encoder::Auto`], best first.
const CHOICES: [Encoder; 5] = [
    Encoder::Nvenc,
    Encoder::Amf,
    Encoder::Qsv,
    Encoder::VideoToolbox,
    Encoder::X264,
];

/// Whether a `libobs` encoder type belongs to this choice.
fn is_kind(kind: &str, choice: Encoder) -> bool {
    match choice {
        Encoder::Nvenc => kind == "obs_nvenc_h264_tex",
        Encoder::Amf => kind == "h264_texture_amf",
        Encoder::Qsv => kind == "obs_qsv11_v2",
        // The names come from macOS and differ per chip.
        Encoder::VideoToolbox => {
            kind.starts_with("com.apple.videotoolbox")
                && (kind.ends_with(".avc") || kind.ends_with(".h264.gva"))
        }
        Encoder::X264 => kind == X264,
        Encoder::Auto => false,
    }
}

/// The encoders to try, best first. x264 is always the last resort (LOW-01).
fn encoder_order(choice: Encoder, available: &[String]) -> Vec<String> {
    let order: &[Encoder] = match &choice {
        Encoder::Auto => &CHOICES,
        Encoder::X264 => &[Encoder::X264],
        one => &[*one, Encoder::X264],
    };
    order
        .iter()
        .filter_map(|&wanted| available.iter().find(|kind| is_kind(kind, wanted)).cloned())
        .collect()
}

/// Why an output did not start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OutputError {
    AlreadyRunning,
    NoDestination,
    NoKey,
    Folder,
    Encoder,
    Unavailable,
    Engine(EngineError),
    /// Refused, with the details that `libobs` gave.
    Start(Option<String>),
}

impl fmt::Display for OutputError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::AlreadyRunning => "This is already running.",
            Self::NoDestination => "This destination does not exist any more.",
            Self::NoKey => "Enter the stream key first.",
            Self::Folder => "The recording folder cannot be used. Choose another one.",
            Self::Encoder => "No video encoder works on this computer.",
            Self::Unavailable => "A part of the app is missing. Install it again.",
            Self::Engine(error) => return error.fmt(f),
            Self::Start(Some(details)) => return write!(f, "Could not start. {details}"),
            Self::Start(None) => "Could not start. The log has details.",
        })
    }
}

impl std::error::Error for OutputError {}

#[cfg(test)]
mod tests {
    use super::*;

    fn order(choice: Encoder, available: &[&str]) -> Vec<String> {
        let available: Vec<_> = available.iter().map(ToString::to_string).collect();
        encoder_order(choice, &available)
    }

    #[test]
    fn hardware_encoders_come_first() {
        let available = [X264, "obs_qsv11_v2", "obs_nvenc_h264_tex", "ffmpeg_aac"];
        assert_eq!(
            order(Encoder::Auto, &available),
            ["obs_nvenc_h264_tex", "obs_qsv11_v2", X264]
        );
        assert_eq!(order(Encoder::Qsv, &available), ["obs_qsv11_v2", X264]);
        assert_eq!(order(Encoder::X264, &available), [X264]);
        assert_eq!(order(Encoder::Amf, &available), [X264]);
    }

    #[test]
    fn finds_the_h264_encoder_of_macos() {
        let hevc = "com.apple.videotoolbox.videoencoder.ave.hevc";
        let h264 = "com.apple.videotoolbox.videoencoder.ave.avc";
        assert_eq!(order(Encoder::Auto, &[hevc, h264, X264]), [h264, X264]);
    }
}
