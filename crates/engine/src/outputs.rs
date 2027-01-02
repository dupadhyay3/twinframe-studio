use std::{
    collections::{BTreeMap, VecDeque},
    fmt, fs,
    path::{Path, PathBuf},
    sync::mpsc::{Receiver, Sender, channel},
    thread::sleep,
    time::{Duration, Instant},
};

use obs::{AudioEncoder, Canvas, Data, Obs, Output, OutputEvent, StopReason, VideoEncoder};
use obs_sys::obs_output_t;
use twinframe_core::{
    Codec, Destination, Encoder, Layout, Protocol, RecordingQuality, Settings, Source,
};

use crate::EngineError;

const FILE_NAME: &str = "TwinFrame %CCYY-%MM-%DD %hh-%mm-%ss";
const X264: &str = "obs_x264";
const APPLE: &str = "com.apple.videotoolbox";
const AAC: &str = "ffmpeg_aac";
/// More players and video editors open it in an MP4 file than FLAC or PCM.
const ALAC: &str = "ffmpeg_alac";
/// Exists only where a virtual camera is installed.
const CAMERA: &str = "virtualcam_output";
/// How long a stream may take to send its last pictures.
const LAST_PICTURES: Duration = Duration::from_secs(10);
const RTMP: &str = "rtmp_output";
/// The thread that connects an RTMP stream reports the result shortly before it
/// ends. `libobs` crashes if the stream is stopped or freed in between, because it
/// then waits for a thread that is gone. So events wait this long.
const SETTLE: Duration = Duration::from_millis(50);

/// Identifies something that can be started and stopped on its own (ORI-10).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OutputId {
    Recording(Layout),
    Replay(Layout),
    /// Goes nowhere.
    Test(Layout),
    /// A camera that other programs can use (VID-06).
    Camera(Layout),
    /// A stream to the destination with this ID.
    Stream(u64),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OutputState {
    Starting,
    Running,
    /// The connection was lost and is being restored (OUT-06).
    Reconnecting,
    /// A recording that waits to go on.
    Paused,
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
    /// Streams that ended before they had a connection. `libobs` cannot stop those,
    /// so they stay here until the connection fails, or comes and is closed.
    leaving: Vec<(OutputId, Running)>,
    /// Those of `leaving` that [`Self::poll`] has not told about yet.
    left: Vec<OutputStatus>,
    /// For each layout, the shared encoder and the one of its recording.
    video: [[Option<VideoEncoder>; 2]; 2],
    /// One for each track, for all but recordings.
    audio: [Option<AudioEncoder>; Source::TRACKS as usize],
    /// Tells a new output apart from an earlier one with the same ID.
    next_token: u64,
    sender: Sender<(u64, OutputEvent)>,
    events: Receiver<(u64, OutputEvent)>,
    /// Events that wait for [`SETTLE`].
    settling: VecDeque<(Instant, u64, OutputEvent)>,
}

#[derive(Debug)]
struct Running {
    token: u64,
    /// Whether it is an RTMP stream.
    rtmp: bool,
    layout: Layout,
    /// Whether it uses the shared video encoder of its layout.
    shares: bool,
    state: OutputState,
    /// When a stream that ends must be gone.
    deadline: Option<Instant>,
    delay: Duration,
    /// Why the app ends it, unless the user asked for it.
    reason: Option<String>,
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
    stream: Option<Stream<'a>>,
}

struct Stream<'a> {
    server: &'a str,
    key: &'a str,
    protocol: Protocol,
    delay_seconds: u32,
}

impl Default for Outputs {
    fn default() -> Self {
        let (sender, events) = channel();
        Self {
            running: BTreeMap::new(),
            leaving: Vec::new(),
            left: Vec::new(),
            video: Default::default(),
            audio: Default::default(),
            next_token: 0,
            sender,
            events,
            settling: VecDeque::new(),
        }
    }
}

impl Outputs {
    pub(crate) fn any_running(&self) -> bool {
        !self.running.is_empty() || !self.leaving.is_empty()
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
        let format = format!("{FILE_NAME} {}", label(layout));
        let name = canvas.core().dated_file_name(&format, "mp4");
        let file = free_path(folder.join(name));
        let path = file.to_str().ok_or(OutputError::Folder)?;
        // `path` is the first file; the others are for those after a split.
        let data = Data::new()
            .text("path", path)
            .text("directory", folder.to_str().ok_or(OutputError::Folder)?)
            .text("format", &format)
            .text("extension", "mp4")
            .flag("allow_spaces", true)
            .flag("split_file", true)
            .int("max_time_sec", i64::from(settings.split_minutes) * 60);
        let request = Request {
            id: OutputId::Recording(layout),
            layout,
            kind: "mp4_output",
            data,
            tracks,
            stream: None,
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
            .int("max_size_mb", replay_megabytes(settings, layout, seconds));
        let request = Request {
            id: OutputId::Replay(layout),
            layout,
            kind: "replay_buffer",
            data,
            tracks,
            stream: None,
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
            stream: None,
        };
        self.start(canvas, settings, request)
    }

    /// There is only one virtual camera, so it shows one layout at a time.
    pub(crate) fn start_camera(
        &mut self,
        canvas: &Canvas,
        layout: Layout,
    ) -> Result<(), OutputError> {
        let core = canvas.core();
        if !has_camera(core) {
            return Err(OutputError::NoCamera);
        }
        let is_camera = |id: &OutputId| matches!(id, OutputId::Camera(_));
        if self.running.keys().any(is_camera) {
            return Err(OutputError::CameraInUse);
        }
        self.next_token += 1;
        let output = Output::new(
            core,
            CAMERA,
            "Virtual camera",
            &Data::new(),
            self.next_token,
            self.sender.clone(),
        )
        .ok_or(OutputError::Unavailable)?;
        output.set_pictures(canvas);
        if !output.start() {
            return Err(OutputError::Start(output.last_error()));
        }
        self.running.insert(
            OutputId::Camera(layout),
            Running {
                token: self.next_token,
                rtmp: false,
                layout,
                shares: false,
                state: OutputState::Starting,
                deadline: None,
                delay: Duration::ZERO,
                reason: None,
                output,
            },
        );
        Ok(())
    }

    pub(crate) fn encoder_name(&self, layout: Layout) -> Option<&'static str> {
        let encoder = self.video[layout as usize].iter().flatten().next()?;
        let kind = encoder.kind();
        let makes = |choice| CODECS.iter().any(|&codec| is_kind(&kind, choice, codec));
        let choice = CHOICES.iter().find(|&&choice| makes(choice))?;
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
            .is_some_and(|running| running.output.call("save", &[]))
    }

    /// Pauses or resumes all recordings. Changes nothing if a stream or replay
    /// would pause too.
    pub(crate) fn pause_recordings(&mut self, on: bool) -> Result<(), OutputError> {
        let (from, to) = if on {
            (OutputState::Running, OutputState::Paused)
        } else {
            (OutputState::Paused, OutputState::Running)
        };
        let shared = |layout| {
            let users = self.running.values();
            users.filter(|r| r.shares && r.layout == layout).count() > 1
        };
        if on
            && self
                .recordings()
                .any(|running| running.shares && shared(running.layout))
        {
            return Err(OutputError::PauseShared);
        }
        let recordings = self.running.iter_mut();
        let mut changed = false;
        for (_, running) in
            recordings.filter(|(id, r)| matches!(id, OutputId::Recording(_)) && r.state == from)
        {
            if !running.output.pause(on) {
                return Err(OutputError::Start(running.output.last_error()));
            }
            running.state = to.clone();
            changed = true;
        }
        changed.then_some(()).ok_or(OutputError::NotRecording)
    }

    /// Goes on in a new file at the next key frame (OUT-09).
    pub(crate) fn split_recordings(&self) -> bool {
        self.call_recordings("split_file", &[])
    }

    /// Marks this moment in the recordings (OUT-10). An empty name gets a number.
    pub(crate) fn add_chapter(&self, name: &str) -> bool {
        self.call_recordings("add_chapter", &[("chapter_name", name)])
    }

    /// Whether at least one recording did it.
    fn call_recordings(&self, procedure: &str, texts: &[(&str, &str)]) -> bool {
        let called = |running: &&Running| running.output.call(procedure, texts);
        self.recordings().filter(called).count() > 0
    }

    fn recordings(&self) -> impl Iterator<Item = &Running> {
        let recordings = self.running.iter();
        recordings
            .filter(|(id, _)| matches!(id, OutputId::Recording(_)))
            .map(|(_, running)| running)
    }

    pub(crate) fn start_stream(
        &mut self,
        canvas: &Canvas,
        destination: &Destination,
        settings: &Settings,
        server: &str,
        key: &str,
    ) -> Result<(), OutputError> {
        let protocol = Protocol::of_server(server).ok_or(OutputError::NoAddress)?;
        if key.trim().is_empty() && protocol.needs_key() {
            return Err(OutputError::NoKey);
        }
        // A lower bitrate would also reach everything that shares the encoder.
        let shares = |other: &Destination| other.layout == destination.layout && other.enabled;
        let alone =
            settings.streams().filter(shares).count() <= 1 && !self.uses(destination.layout);
        let request = Request {
            id: OutputId::Stream(destination.id),
            layout: destination.layout,
            kind: match protocol {
                Protocol::Rtmp => RTMP,
                Protocol::MpegTs => "ffmpeg_mpegts_muxer",
                Protocol::Whip => "whip_output",
            },
            data: Data::new().flag("dyn_bitrate", alone),
            tracks: 1,
            stream: Some(Stream {
                server,
                key: key.trim(),
                protocol,
                delay_seconds: settings.delay_seconds,
            }),
        };
        self.start(canvas, settings, request)
    }

    /// A stream with a delay still sends what waits. A second call ends it now.
    pub(crate) fn stop(&mut self, id: OutputId) {
        let Some(running) = self.running.get_mut(&id) else {
            return;
        };
        let is_stream = matches!(id, OutputId::Stream(_));
        // Without a delay, this means that `poll` has not told of the connection yet.
        let connects = running.state == OutputState::Starting && running.delay.is_zero();
        if is_stream && (connects || !running.output.is_active()) {
            running.state = OutputState::Stopped(running.reason.take());
            self.left.push(running.status(id));
            self.leaving.extend(self.running.remove_entry(&id));
        } else if running.state != OutputState::Stopping {
            running.state = OutputState::Stopping;
            running.deadline = is_stream.then(|| Instant::now() + running.delay + LAST_PICTURES);
            running.output.stop();
        } else if is_stream {
            running.output.stop_now();
        }
    }

    pub(crate) fn end(&mut self, id: OutputId, reason: String) {
        if let Some(running) = self.running.get_mut(&id)
            && running.state != OutputState::Stopping
        {
            running.reason = Some(reason);
            self.stop(id);
            // What still waits has nowhere to go.
            self.stop(id);
        }
    }

    /// Ends streams whose connection does not take the last pictures.
    fn end_late(&mut self) {
        let is_late = |r: &&mut Running| r.deadline.is_some_and(|end| end < Instant::now());
        for running in self.running.values_mut().filter(is_late) {
            running.deadline = None;
            running.output.stop_now();
        }
    }

    fn next_event(&mut self) -> Option<(u64, OutputEvent)> {
        let now = Instant::now();
        let new = self.events.try_iter();
        self.settling
            .extend(new.map(|(token, event)| (now, token, event)));
        let settled = |(since, ..): &mut (Instant, _, _)| now.duration_since(*since) >= SETTLE;
        let (_, token, event) = self.settling.pop_front_if(settled)?;
        Some((token, event))
    }

    /// Handles an event of a stream that ended before it had a connection.
    fn leave(&mut self, index: usize, event: &OutputEvent) {
        let output = &self.leaving[index].1.output;
        match event {
            OutputEvent::Stopped(_) => {
                self.leaving.remove(index);
                self.drop_idle_encoders();
            }
            _ if output.is_active() => output.stop_now(),
            _ => {}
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
        self.end_late();
        let mut changed = std::mem::take(&mut self.left);
        while let Some((token, event)) = self.next_event() {
            if let Some(index) = self.leaving.iter().position(|(_, r)| r.token == token) {
                self.leave(index, &event);
                continue;
            }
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
                    running.state = OutputState::Stopped(running.reason.take().or(problem));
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

    /// Whether something uses the shared video encoder of this layout.
    fn uses(&self, layout: Layout) -> bool {
        let leaving = self.leaving.iter().map(|(_, running)| running);
        let mut all = self.running.values().chain(leaving);
        all.any(|r| r.shares && r.layout == layout)
    }

    fn drop_idle_encoders(&mut self) {
        for layout in Layout::ALL {
            if !self.uses(layout) {
                self.video[layout as usize][0] = None;
            }
            if !self.running.contains_key(&OutputId::Recording(layout)) {
                self.video[layout as usize][1] = None;
            }
        }
        if !self.any_running() {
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

    /// Everything of one layout shares a video encoder, unless the settings keep
    /// recordings apart. All share the audio encoders, except recordings: audio is
    /// cheap to encode, and a pause must not reach the others. WebRTC needs another
    /// kind of audio.
    fn try_start(
        &mut self,
        canvas: &Canvas,
        settings: &Settings,
        request: &Request<'_>,
    ) -> Result<(), OutputError> {
        let layout = request.layout;
        let core = canvas.core();
        let is_recording = matches!(request.id, OutputId::Recording(_));
        let shares = !(is_recording && settings.separates_recordings());
        let mut others = self.running.values().filter(|r| r.layout == layout);
        if shares && others.any(|r| r.shares && r.state == OutputState::Paused) {
            return Err(OutputError::Paused);
        }
        let is_whip = |stream: &Stream<'_>| stream.protocol == Protocol::Whip;
        let codec = if request.stream.as_ref().is_some_and(is_whip) {
            // Browsers play no AAC over WebRTC.
            Some("ffmpeg_opus")
        } else if is_recording && settings.lossless_audio {
            Some(ALAC)
        } else {
            is_recording.then_some(AAC)
        };
        let audio = (0..self.audio.len())
            .filter(|track| request.tracks & (1 << track) != 0)
            .map(|track| {
                let Some(codec) = codec else {
                    return self.shared_audio_encoder(core, settings, track);
                };
                let name = format!("{:?} track {}", request.id, track + 1);
                audio_encoder(core, settings, codec, &name, track)
            })
            .collect::<Option<Vec<_>>>()
            .ok_or(OutputError::Encoder)?;

        let slot = usize::from(!shares);
        let kinds = match self.video[layout as usize][slot] {
            Some(_) => vec![None],
            None => encoder_order(
                settings.encoder,
                codec_of(settings, shares),
                &core.encoder_kinds(),
            )
            .into_iter()
            .map(Some)
            .collect(),
        };
        let mut error = OutputError::Encoder;
        for kind in kinds {
            if let Some(kind) = kind {
                self.video[layout as usize][slot] =
                    video_encoder(canvas, layout, settings, &kind, shares);
            }
            let Some(video) = &self.video[layout as usize][slot] else {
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
            if let Some(stream) = &request.stream {
                let (service, key_name) = match stream.protocol {
                    Protocol::Rtmp | Protocol::MpegTs => ("rtmp_custom", "key"),
                    Protocol::Whip => ("whip_custom", "bearer_token"),
                };
                let data = Data::new()
                    .text("server", stream.server)
                    .text(key_name, stream.key);
                if !output.set_service(service, &data) {
                    return Err(OutputError::Unavailable);
                }
                output.set_delay(stream.delay_seconds);
            }
            if output.start() {
                let delay = request.stream.as_ref().map_or(0, |s| s.delay_seconds);
                self.running.insert(
                    request.id,
                    Running {
                        token: self.next_token,
                        rtmp: request.kind == RTMP,
                        layout,
                        shares,
                        state: OutputState::Starting,
                        deadline: None,
                        delay: Duration::from_secs(u64::from(delay)),
                        reason: None,
                        output,
                    },
                );
                return Ok(());
            }
            error = OutputError::Start(output.last_error());
        }
        Err(error)
    }

    fn shared_audio_encoder(
        &mut self,
        core: &Obs,
        settings: &Settings,
        track: usize,
    ) -> Option<AudioEncoder> {
        let encoder = &mut self.audio[track];
        if encoder.is_none() {
            *encoder = audio_encoder(core, settings, AAC, &format!("Track {}", track + 1), track);
        }
        encoder.clone()
    }
}

impl Drop for Outputs {
    fn drop(&mut self) {
        // `libobs` crashes if a connection comes while it frees the output.
        let running = self.running.values();
        let all = running.chain(self.leaving.iter().map(|(_, running)| running));
        let (rtmp, others): (Vec<_>, Vec<_>) = all
            .filter(|running| !running.output.is_active())
            .partition(|running| running.rtmp);
        // This waits for the connection.
        for running in others {
            running.output.stop_now();
        }
        // This does so as well for RTMP, but is not safe (see `SETTLE`). A stream
        // without a connection always reports how it ends.
        let mut connecting: Vec<_> = rtmp.iter().map(|running| running.token).collect();
        connecting.retain(|token| {
            !self
                .settling
                .iter()
                .any(|(_, settling, _)| settling == token)
        });
        while !connecting.is_empty()
            && let Ok((ended, _)) = self.events.recv()
        {
            connecting.retain(|&token| token != ended);
        }
        if !rtmp.is_empty() {
            sleep(SETTLE);
        }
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

/// The one of macOS needs a signature that Apple only gives to paying developers,
/// so it cannot start.
pub(crate) fn has_camera(core: &Obs) -> bool {
    cfg!(not(target_os = "macos")) && core.output_kinds().iter().any(|kind| kind == CAMERA)
}

fn audio_encoder(
    core: &Obs,
    settings: &Settings,
    kind: &str,
    name: &str,
    track: usize,
) -> Option<AudioEncoder> {
    let data = Data::new().int("bitrate", i64::from(settings.audio_bitrate_kbps));
    AudioEncoder::new(core, kind, name, &data, track)
}

fn label(layout: Layout) -> &'static str {
    match layout {
        Layout::Horizontal => "Horizontal",
        Layout::Vertical => "Vertical",
    }
}

/// Room for the whole replay in memory, with some to spare: the replay gets shorter
/// where it does not fit.
fn replay_megabytes(settings: &Settings, layout: Layout, seconds: u32) -> i64 {
    let audio = settings.audio_bitrate_kbps * Source::TRACKS;
    let kbps = i64::from(settings.output(layout).bitrate_kbps + audio);
    (kbps * i64::from(seconds) / 8000 * 3 / 2).max(512)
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
    shares: bool,
) -> Option<VideoEncoder> {
    let output = settings.output(layout);
    let data = Data::new()
        .text("rate_control", "CBR")
        .int("bitrate", i64::from(output.bitrate_kbps))
        // Streaming services ask for a key frame every two seconds.
        .int("keyint_sec", 2);
    let mut streams = settings.streams();
    // Pictures that refer to later ones stutter over WebRTC, and each key frame
    // must be complete.
    let data = if streams
        .any(|d| d.layout == layout && d.enabled && d.protocol() == Some(Protocol::Whip))
    {
        data.int("bf", 0).flag("repeat_headers", true)
    } else {
        data
    };
    let data = if shares {
        data
    } else {
        steady_quality(data, kind, settings, output.size(layout))
    };
    let data = match kind {
        _ if !settings.low_end => data,
        _ if kind.contains("nvenc") => data.text("preset", "p2").text("multipass", "disabled"),
        _ if kind.contains("qsv") => data.text("target_usage", "TU7"),
        _ if kind.contains("amf") => data.text("preset", "speed"),
        X264 => data.text("preset", "ultrafast"),
        _ => data,
    };
    VideoEncoder::new(canvas, kind, &format!("{} video", label(layout)), &data)
}

/// Replaces the bitrate with a steady quality, with the values of the simple mode
/// of OBS. Smaller pictures need a better one.
fn steady_quality(data: Data, kind: &str, settings: &Settings, size: (u32, u32)) -> Data {
    let (level, apple) = match settings.recording_quality {
        RecordingQuality::Stream => return data,
        RecordingQuality::High => (23, 50),
        RecordingQuality::Highest => (16, 70),
    };
    let diagonal = f64::from(size.0).hypot(f64::from(size.1));
    let level = level - ((1.0 - diagonal.min(2000.0) / 2000.0) * 10.0) as i64;
    match kind {
        X264 => data.text("rate_control", "CRF").int("crf", level),
        _ if kind.starts_with(APPLE) => data.text("rate_control", "CRF").int("quality", apple),
        _ => data.text("rate_control", "CQP").int("cqp", level),
    }
}

/// The format of the pictures for a stream or a recording.
fn codec_of(settings: &Settings, shares: bool) -> Codec {
    if shares {
        Codec::H264
    } else {
        settings.recording_codec
    }
}

/// The encoders of [`Encoder::Auto`], best first.
const CHOICES: [Encoder; 5] = [
    Encoder::Nvenc,
    Encoder::Amf,
    Encoder::Qsv,
    Encoder::VideoToolbox,
    Encoder::X264,
];

const CODECS: [Codec; 3] = [Codec::H264, Codec::Hevc, Codec::Av1];

/// Whether a `libobs` encoder type belongs to this choice and makes this codec.
fn is_kind(kind: &str, choice: Encoder, codec: Codec) -> bool {
    let is = |names: [&str; 3]| kind == names[codec as usize];
    match choice {
        Encoder::Nvenc => is([
            "obs_nvenc_h264_tex",
            "obs_nvenc_hevc_tex",
            "obs_nvenc_av1_tex",
        ]),
        Encoder::Amf => is(["h264_texture_amf", "h265_texture_amf", "av1_texture_amf"]),
        Encoder::Qsv => is(["obs_qsv11_v2", "obs_qsv11_hevc", "obs_qsv11_av1"]),
        // The names come from macOS and differ per chip.
        Encoder::VideoToolbox => {
            kind.starts_with(APPLE)
                && match codec {
                    Codec::H264 => kind.ends_with(".avc") || kind.ends_with(".h264.gva"),
                    Codec::Hevc => kind.ends_with(".hevc") || kind.ends_with(".hevc.gva"),
                    Codec::Av1 => false,
                }
        }
        Encoder::X264 => codec == Codec::H264 && kind == X264,
        Encoder::Auto => false,
    }
}

/// The encoders to try, best first. Without one for this codec, H.264 is used, and
/// x264 is always the last resort (LOW-01).
fn encoder_order(choice: Encoder, codec: Codec, available: &[String]) -> Vec<String> {
    let order: &[Encoder] = match &choice {
        Encoder::Auto => &CHOICES,
        Encoder::X264 => &[Encoder::X264],
        one => &[*one, Encoder::X264],
    };
    let codecs: &[Codec] = match &codec {
        Codec::H264 => &[Codec::H264],
        other => &[*other, Codec::H264],
    };
    let wanted = codecs
        .iter()
        .flat_map(|&codec| order.iter().map(move |&choice| (choice, codec)));
    wanted
        .filter_map(|(choice, codec)| {
            let mut kinds = available.iter();
            kinds.find(|kind| is_kind(kind, choice, codec)).cloned()
        })
        .collect()
}

/// Why an output did not start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OutputError {
    AlreadyRunning,
    NoDestination,
    /// The server address is missing or not right.
    NoAddress,
    NoKey,
    Folder,
    Encoder,
    Unavailable,
    NotRecording,
    /// The recording shares its encoder with something that must go on.
    PauseShared,
    /// A paused recording holds the encoder.
    Paused,
    NoCamera,
    CameraInUse,
    Engine(EngineError),
    /// Refused, with the details that `libobs` gave.
    Start(Option<String>),
}

impl fmt::Display for OutputError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::AlreadyRunning => "This is already running.",
            Self::NoDestination => "This destination does not exist any more.",
            Self::NoAddress => "Enter the server address in Settings first.",
            Self::NoKey => "Enter the stream key in Settings first.",
            Self::Folder => "The recording folder cannot be used. Choose another one in Settings.",
            Self::Encoder => "No video encoder works on this computer.",
            Self::Unavailable => "A part of the app is missing. Install it again.",
            Self::NotRecording => "Start a recording first.",
            Self::PauseShared => {
                "The recording shares its video encoder with a stream or replay, which would pause \
                 too. Turn on \u{201c}Encode recordings separately\u{201d} in Settings, under Advanced settings, \
                 before the next recording."
            }
            Self::Paused => "Resume or stop the paused recording first.",
            Self::NoCamera => "There is no virtual camera on this computer.",
            Self::CameraInUse => {
                "The virtual camera shows one layout at a time. Stop it first, then start the other."
            }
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
        encoder_order(choice, Codec::H264, &available)
    }

    #[test]
    fn other_codecs_fall_back_to_h264() {
        let kinds = ["obs_nvenc_h264_tex", "obs_qsv11_v2", "obs_qsv11_hevc", X264];
        let available = kinds.map(String::from);
        assert_eq!(
            encoder_order(Encoder::Auto, Codec::Hevc, &available),
            ["obs_qsv11_hevc", "obs_nvenc_h264_tex", "obs_qsv11_v2", X264]
        );
        assert_eq!(encoder_order(Encoder::X264, Codec::Av1, &available), [X264]);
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
    fn long_replays_get_enough_memory() {
        let mut settings = Settings::default();
        settings.horizontal.bitrate_kbps = 20_000;
        let size = |seconds| replay_megabytes(&settings, Layout::Horizontal, seconds);
        assert_eq!(size(30), 512);
        // Ten minutes of 20 Mbps are 1500 MB.
        assert!((1500..3000).contains(&size(600)));
    }

    #[test]
    fn finds_the_h264_encoder_of_macos() {
        let hevc = "com.apple.videotoolbox.videoencoder.ave.hevc";
        let h264 = "com.apple.videotoolbox.videoencoder.ave.avc";
        assert_eq!(order(Encoder::Auto, &[hevc, h264, X264]), [h264, X264]);
    }
}
