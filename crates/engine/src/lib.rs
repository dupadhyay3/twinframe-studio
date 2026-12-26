//! Applies the scene model to `libobs`: two canvases, shared sources, one audio
//! mix, recordings and streams.

mod kinds;
mod outputs;
mod scenes;

use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
};

use obs::{Canvas, Obs, VideoError, VideoSettings};
use obs_sys::obs_output_t;
use twinframe_core::{Collection, FilterId, Layout, Scene, SceneId, Service, Settings, SourceId};

pub use kinds::{Category, SourceChoice, source_choices};
pub use outputs::{OutputError, OutputId, OutputState, OutputStatus};
pub use scenes::{OutsideChange, OutsideSettings};

use outputs::Outputs;
use scenes::Scenes;

/// The running streaming engine.
#[derive(Debug)]
pub struct Engine {
    // Fields drop in this order: outputs use the canvases, and all use the core.
    outputs: Outputs,
    scenes: Scenes,
    canvases: [Canvas; 2],
    video: [VideoSettings; 2],
    gpu: u32,
    core: Obs,
}

impl Engine {
    /// Starts video for both layouts on a graphics card, and audio. Load the modules afterwards.
    pub fn new(core: &Obs, settings: &Settings, gpu: u32) -> Result<Self, EngineError> {
        let video = video(settings, gpu);
        core.reset_video(video[0]).map_err(EngineError::Video)?;
        if !core.reset_audio() {
            return Err(EngineError::Audio);
        }
        let vertical = core
            .new_canvas("Vertical", video[1])
            .ok_or(EngineError::VerticalCanvas)?;
        Ok(Self {
            outputs: Outputs::default(),
            scenes: Scenes::default(),
            canvases: [core.main_canvas(), vertical],
            video,
            gpu,
            core: core.clone(),
        })
    }

    pub fn core(&self) -> &Obs {
        &self.core
    }

    pub fn canvas(&self, layout: Layout) -> &Canvas {
        &self.canvases[layout as usize]
    }

    /// Makes `libobs` match the model. Only differences are applied, so this can
    /// run after every edit.
    pub fn apply(&mut self, model: &Collection) {
        self.scenes.apply(&self.core, &self.canvases, model);
    }

    /// Keeps a copy of a scene on air from the next [`Self::apply`] on, whatever
    /// is current, or shows the current scene again (VID-04). The copy does not
    /// follow changes of the scene, but its sources do.
    pub fn hold(&mut self, scene: Option<Scene>) {
        self.scenes.hold(scene);
    }

    /// Removes every scene and source, before another collection is applied.
    pub fn clear(&mut self) {
        self.scenes.clear(&self.core, &self.canvases);
    }

    /// Uses the frame rate and quality of the settings. While something is live
    /// or recording, changes wait until everything has stopped.
    ///
    /// Each canvas scales its own picture. Scaling per encoder would add a canvas
    /// each time, and `libobs` holds back the audio while it draws them.
    ///
    /// Not directly after the first [`Self::apply`]: a source that was never
    /// drawn stays black if video restarts then.
    pub fn configure(&mut self, settings: &Settings) -> Result<(), EngineError> {
        let video = video(settings, self.gpu);
        if self.video == video || self.outputs.any_running() {
            return Ok(());
        }
        // Stays unequal after an error, so that the next call tries again.
        self.video[0].fps = 0;
        self.core
            .reset_video(video[0])
            .map_err(EngineError::Video)?;
        if !self.canvas(Layout::Vertical).reset(video[1]) {
            return Err(EngineError::VerticalCanvas);
        }
        self.video = video;
        Ok(())
    }

    /// The live source, for its properties and picture size.
    pub fn source(&self, id: SourceId) -> Option<&obs::Source> {
        self.scenes.source(id)
    }

    /// Silences these sources, and only these, whatever the model says. Takes
    /// effect at once and for sources that are added later (AUD-08).
    pub fn set_silent(&mut self, silent: BTreeSet<SourceId>) {
        self.scenes.set_silent(silent);
    }

    pub fn filter(&self, source: SourceId, filter: FilterId) -> Option<&obs::Source> {
        self.scenes.filter(source, filter)
    }

    /// The transition between scenes, for its properties. `None` for a cut.
    pub fn transition(&self) -> Option<&obs::Source> {
        self.scenes.transition()
    }

    /// The `libobs` scene of one layout.
    pub fn scene(&self, id: SceneId, layout: Layout) -> Option<&obs::Scene> {
        self.scenes.scene(id, layout)
    }

    /// The loudest peak in dB of each source with sound since the last call.
    pub fn take_levels(&self) -> impl Iterator<Item = (SourceId, f32)> + '_ {
        self.scenes.take_levels()
    }

    /// Records a layout into a folder and returns the file (ORI-12, OUT-03).
    pub fn start_recording(
        &mut self,
        layout: Layout,
        settings: &Settings,
        folder: &Path,
    ) -> Result<PathBuf, OutputError> {
        self.configure(settings).map_err(OutputError::Engine)?;
        let tracks = self.scenes.tracks();
        self.outputs.start_recording(
            &self.canvases[layout as usize],
            layout,
            settings,
            folder,
            tracks,
        )
    }

    /// Encodes a layout and throws the result away, to see whether the computer
    /// keeps up (UX-01).
    pub fn start_test(&mut self, layout: Layout, settings: &Settings) -> Result<(), OutputError> {
        self.configure(settings).map_err(OutputError::Engine)?;
        self.outputs
            .start_test(&self.canvases[layout as usize], layout, settings)
    }

    /// Shows a layout in the virtual camera (VID-06).
    pub fn start_camera(&mut self, layout: Layout, settings: &Settings) -> Result<(), OutputError> {
        self.configure(settings).map_err(OutputError::Engine)?;
        self.outputs
            .start_camera(&self.canvases[layout as usize], layout)
    }

    pub fn has_camera(&self) -> bool {
        outputs::has_camera(&self.core)
    }

    /// What encodes this layout now, such as "NVIDIA graphics card".
    pub fn encoder_name(&self, layout: Layout) -> Option<&'static str> {
        self.outputs.encoder_name(layout)
    }

    /// Frames that were drawn too late or not encoded in time, and all frames.
    pub fn lost_frames(&self) -> (u64, u64) {
        let (late, all) = self.core.lagged_frames();
        let skipped = Layout::ALL.map(|layout| self.canvas(layout).skipped_frames().0);
        let lost = skipped.into_iter().fold(late, u32::max);
        (lost.into(), all.into())
    }

    /// Keeps the last seconds in memory until they are saved (OUT-05).
    pub fn start_replay(
        &mut self,
        layout: Layout,
        settings: &Settings,
        folder: &Path,
        seconds: u32,
    ) -> Result<(), OutputError> {
        self.configure(settings).map_err(OutputError::Engine)?;
        let tracks = self.scenes.tracks();
        self.outputs.start_replay(
            &self.canvases[layout as usize],
            layout,
            settings,
            folder,
            seconds,
            tracks,
        )
    }

    /// Writes the replay to its folder. Returns `false` if none is running.
    pub fn save_replay(&self, layout: Layout) -> bool {
        self.outputs.save_replay(layout)
    }

    /// Pauses or resumes all recordings.
    pub fn pause_recordings(&mut self, on: bool) -> Result<(), OutputError> {
        self.outputs.pause_recordings(on)
    }

    /// Continues the recordings in new files (OUT-09). Returns `false` if none is
    /// running.
    pub fn split_recordings(&self) -> bool {
        self.outputs.split_recordings()
    }

    /// Adds a chapter to the recordings, with a number for an empty name (OUT-10).
    /// Returns `false` if none is running.
    pub fn add_chapter(&self, name: &str) -> bool {
        self.outputs.add_chapter(name)
    }

    /// Streams to one destination of the settings (ORI-10, OUT-04).
    pub fn start_stream(
        &mut self,
        destination: u64,
        settings: &Settings,
        key: &str,
    ) -> Result<(), OutputError> {
        let entry = settings.stream(destination);
        let entry = entry.ok_or(OutputError::NoDestination)?;
        // The whole address is secret there, and there is no key.
        let (server, key) = match entry.service {
            Service::RestreamWhip if key.trim().is_empty() => return Err(OutputError::NoAddress),
            Service::RestreamWhip => (key.trim(), ""),
            _ => (entry.server(), key),
        };
        self.start_stream_to(destination, settings, server, key)
    }

    /// The same, to a server that an account gave (ACC-01).
    pub fn start_stream_to(
        &mut self,
        destination: u64,
        settings: &Settings,
        server: &str,
        key: &str,
    ) -> Result<(), OutputError> {
        self.configure(settings).map_err(OutputError::Engine)?;
        let entry = settings.stream(destination);
        let entry = entry.ok_or(OutputError::NoDestination)?;
        let server = settings.server_of(destination, server);
        let canvas = &self.canvases[entry.layout as usize];
        self.outputs
            .start_stream(canvas, &entry, settings, &server, key)
    }

    /// Stops an output without touching the others (ORI-11).
    pub fn stop(&mut self, id: OutputId) {
        self.outputs.stop(id);
    }

    /// Ends a stream at once for a reason, which its last state then has.
    pub fn end(&mut self, id: OutputId, reason: String) {
        self.outputs.end(id, reason);
    }

    /// Handles what happened since the last call. Call it regularly; returns the
    /// outputs whose state changed.
    pub fn poll(&mut self) -> Vec<OutputStatus> {
        self.outputs.poll()
    }

    /// Changes that plugins made in `libobs`, such as a source that a remote
    /// control hid. Each is returned once; the model does not have them yet.
    pub fn take_outside_changes(&mut self) -> Vec<OutsideChange> {
        self.scenes.take_outside_changes()
    }

    /// Changes the model to what plugins added, removed, renamed or sorted in
    /// `libobs`. It must be the model of the last [`Self::apply`]. Returns whether
    /// to apply it again. As slow as [`Self::take_outside_settings`].
    pub fn adopt(&mut self, model: &mut Collection) -> bool {
        self.scenes.adopt(&self.core, &self.canvases, model)
    }

    /// Lets sources and filters put into their settings what they tell only when
    /// asked, such as the state of a VST plugin. Call it before saving;
    /// [`Self::take_outside_settings`] then has the changes.
    pub fn complete_settings(&self) {
        self.scenes.complete_settings();
    }

    /// Settings of sources and filters that plugins changed, each once. Slower than
    /// [`Self::take_outside_changes`], so call it about once a second.
    pub fn take_outside_settings(&mut self) -> Vec<OutsideSettings> {
        self.scenes.take_outside_settings()
    }

    /// One running output of a kind, the horizontal one if there is a choice.
    /// Null if none runs. It stays valid until the next [`Self::poll`].
    pub fn output(&self, wanted: impl Fn(OutputId) -> bool) -> *mut obs_output_t {
        self.outputs.pointer(wanted)
    }

    pub fn any_running(&self) -> bool {
        self.outputs.any_running()
    }

    pub fn output_status(&self) -> impl Iterator<Item = OutputStatus> + '_ {
        self.outputs.status()
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        self.clear();
    }
}

fn video(settings: &Settings, gpu: u32) -> [VideoSettings; 2] {
    Layout::ALL.map(|layout| {
        let (width, height) = layout.canvas_size();
        let (output_width, output_height) = settings.output(layout).size(layout);
        VideoSettings {
            width,
            height,
            output_width,
            output_height,
            fps: settings.fps,
            fast_scaling: settings.low_end,
            gpu,
        }
    })
}

/// Why the engine could not start or change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EngineError {
    Video(VideoError),
    VerticalCanvas,
    Audio,
}

impl std::fmt::Display for EngineError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Video(error) => write!(f, "Video could not start: {error}."),
            Self::VerticalCanvas => f.write_str("The vertical layout could not start."),
            Self::Audio => f.write_str("Audio could not start."),
        }
    }
}

impl std::error::Error for EngineError {}
