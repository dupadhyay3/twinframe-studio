//! The state behind the main window, and what each command does to it.

use std::{
    collections::{BTreeMap, BTreeSet},
    env,
    ffi::c_void,
    fs,
    path::{Path, PathBuf},
    thread::{self, JoinHandle},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use obs::{CpuMeter, Display, Gpu, KeepAwake, Kind, Obs, Outline, Properties, Zoom};
use serde_json::{Map, Value, json};
use twinframe_core::{
    AppAction, Collection, CopiedItem, Crop, Destination, Filter, FilterId, FrameWatch, Grab,
    History, Item, ItemBox, ItemId, Layout, ModelError, Place, Platform, Point, Preferences, Rect,
    Role, Scene, SceneId, Seen, Settings, Shortcut, SoundAction, SourceId, StoreError, Stored,
    Transition, Unplaced, WebPage, backup, crop_to_fill, fills, import_obs, import_obs_profile,
    is_newer, load, load_and_back_up, load_backup, named_file, picture_rect, save,
};
use twinframe_engine::{
    Engine, OutputError, OutputId, OutputState, OutsideChange, SourceChoice, source_choices,
};

use crate::{
    accounts::Accounts,
    benchmark::Benchmark,
    bridge::save_picture,
    command::{Command, StudioView},
    disk::{DiskWatch, Shortage},
    hardware_test::{self, HardwareTest},
    hotkeys::{Action, Hotkeys},
    keys,
    levels::Levels,
    log,
    plugins::Plugins,
    saver::{File, Saver},
    state::State,
};

/// Edits of the same thing within this time are undone together.
const SAME_EDIT: Duration = Duration::from_secs(1);
const SAVE_DELAY: Duration = Duration::from_secs(1);
/// How often to look for source settings that plugins changed.
const SETTINGS_CHECK: Duration = Duration::from_secs(1);
/// How long a problem stays before a note can replace it.
const ERROR_TIME: Duration = Duration::from_secs(15);
/// Why the profile cannot change.
const STILL_RUNNING: &str = "Stop streaming, recording, the replay buffer and the virtual camera \
                             before you change the profile.";
/// In window pixels.
const HANDLE_REACH: f32 = 10.0;

/// How long a stream can be without a connection before it ends.
const LONGEST_LOSS: Duration = Duration::from_secs(5 * 60);
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const SNAP_DISTANCE: f32 = 8.0;

pub struct App {
    // Fields drop in this order: forms and displays use the engine.
    form: Option<Form>,
    pub hotkeys: Hotkeys,
    pub gpus: Vec<Gpu>,
    pub plugins: Plugins,
    pub hardware_test: Option<HardwareTest>,
    pub benchmark: Option<Benchmark>,
    computer_watch: FrameWatch,
    network_watch: FrameWatch,
    /// Whether each problem was told since everything last stopped.
    told_slow: [bool; 2],
    /// Since when streams have no connection.
    pub lost: BTreeMap<u64, Instant>,
    displays: Option<[Display; 2]>,
    keep_awake: Option<KeepAwake>,
    pub disk: DiskWatch,
    /// Sources with a file that is gone.
    pub lacking_files: BTreeSet<SourceId>,
    /// Threads that save a picture and return its file.
    pictures: Vec<JoinHandle<Result<PathBuf, String>>>,
    /// Empty at first.
    pub last_picture: PathBuf,
    /// The window for this source has yet to open.
    pub interacting: Option<SourceId>,
    pub accounts: Accounts,
    pub engine: Engine,

    pub model: Collection,
    pub history: History,
    last_edit: Option<(String, Instant)>,
    unsaved_since: Option<Instant>,

    pub settings: Settings,
    pub preferences: Preferences,
    folder: PathBuf,
    log_file: Option<PathBuf>,
    /// What the log page shows.
    pub log: String,
    saver: Saver,
    /// Whether a file could not be written.
    is_unwritten: bool,

    /// While viewers see something else than the edited scene (VID-04).
    pub studio: Option<Studio>,
    pub editing: Layout,
    pub selected: Option<ItemId>,
    /// An item whose place was copied.
    pub copied: Option<Place>,
    pub copied_item: Option<CopiedItem>,
    pub copied_filters: Vec<Filter>,
    preview_sizes: [(u32, u32); 2],
    pub zooms: [Zoom; 2],
    drag: Option<Drag>,
    /// Imported items that wait until their source has a picture.
    unplaced: Vec<Unplaced>,
    /// New items in the vertical layout that wait for the same.
    unfilled: Vec<(SceneId, ItemId)>,
    settings_checked: Instant,
    pub levels: Levels,
    pub choices: Vec<SourceChoice>,
    pub filter_kinds: Vec<Kind>,
    pub transition_kinds: Vec<Kind>,

    pub message: Option<Message>,
    message_count: u64,
    pub state: State,
    pub state_changed: bool,
    pub cpu: Option<CpuMeter>,
    pub measures_costs: bool,
    /// A release that is newer than this app.
    pub new_version: Option<String>,
    /// Whether web pages can be shown in docks.
    pub has_browser: bool,
}

/// What viewers see in Studio Mode.
pub struct Studio {
    pub on_air: Scene,
    pub view: StudioView,
}

pub struct Form {
    pub target: Target,
    pub properties: Properties,
    /// What the properties belong to. They must not be used with another.
    owner: *const c_void,
}

/// Applies a new width or height to both sides, because turned items of a group
/// cannot follow just one.
fn same_shape(from: Rect, to: Rect) -> Rect {
    let factor = if to.width == from.width {
        to.height / from.height
    } else {
        to.width / from.width
    };
    Rect {
        width: from.width * factor,
        height: from.height * factor,
        ..to
    }
}

/// The place of a group that covers its layout, or is whole and as large as it
/// fits. It keeps its shape.
fn around_canvas(layout: Layout, group: Rect, covers: bool) -> Rect {
    let full = Rect::full(layout);
    let (across, down) = (full.width / group.width, full.height / group.height);
    let scale = if covers {
        across.max(down)
    } else {
        across.min(down)
    };
    let (width, height) = (group.width * scale, group.height * scale);
    Rect {
        x: (full.width - width) / 2.0,
        y: (full.height - height) / 2.0,
        width,
        height,
    }
}

/// The size of an item's picture; zero while there is none.
fn picture_size(
    engine: &Engine,
    item: &Item,
    source: &twinframe_core::Source,
    layout: Layout,
) -> (u32, u32) {
    match source.scene {
        Some(_) => layout.canvas_size(),
        None => engine.source(item.source).map_or((0, 0), obs::Source::size),
    }
}

/// What a settings form is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Source(SourceId),
    Filter(SourceId, FilterId),
    Transition,
}

impl Target {
    pub fn source(self) -> Option<SourceId> {
        match self {
            Self::Source(source) | Self::Filter(source, _) => Some(source),
            Self::Transition => None,
        }
    }

    /// The live source, filter or transition.
    pub fn live(self, engine: &Engine) -> Option<&obs::Source> {
        match self {
            Self::Source(source) => engine.source(source),
            Self::Filter(source, filter) => engine.filter(source, filter),
            Self::Transition => engine.transition(),
        }
    }

    fn settings(self, model: &Collection) -> Option<&Map<String, Value>> {
        Some(match self {
            Self::Source(source) => &model.sources().get(&source)?.settings,
            Self::Filter(source, filter) => {
                let mut filters = model.sources().get(&source)?.filters.iter();
                &filters.find(|f| f.id == filter)?.settings
            }
            Self::Transition => &model.transition_to(model.current()).settings,
        })
    }

    fn set_settings(
        self,
        model: &mut Collection,
        settings: Map<String, Value>,
    ) -> Result<(), ModelError> {
        match self {
            Self::Source(source) => model.set_source_settings(source, settings),
            Self::Filter(source, filter) => model.set_filter_settings(source, filter, settings),
            Self::Transition => {
                let old = model.transition_to(model.current()).clone();
                set_transition(model, Transition { settings, ..old })
            }
        }
    }
}

/// A transition with the settings of the old one, if they fit.
fn changed(old: Option<&Transition>, kind: String, duration_ms: u32) -> Transition {
    let settings = old.filter(|old| old.kind == kind);
    Transition {
        settings: settings.map(|old| old.settings.clone()).unwrap_or_default(),
        kind,
        duration_ms,
    }
}

/// Changes the transition of the current scene, or that of all scenes if it has
/// none of its own.
fn set_transition(model: &mut Collection, transition: Transition) -> Result<(), ModelError> {
    if model.current().transition.is_some() {
        model.set_scene_transition(model.current().id, Some(transition))
    } else {
        model.set_transition(transition)
    }
}

struct Drag {
    grab: Grab,
    before: Collection,
}

/// Something to tell the user.
#[derive(Debug, Clone)]
pub struct Message {
    /// Tells a repeated message apart from the first one.
    pub id: u64,
    pub text: String,
    pub is_error: bool,
    /// The lighter settings that would help.
    pub suggestion: Option<String>,
    since: Instant,
}

impl Message {
    /// The page with the fix, for a button. Texts name the page they mean.
    pub fn page(&self) -> Option<&'static str> {
        if self.text.contains("Settings, App, Plugins") {
            Some("plugins")
        } else if self.text.contains("Settings") {
            Some("settings")
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mouse {
    Press,
    Move,
    Release,
}

pub type Outcome = Result<(), String>;

impl App {
    /// Loads what was saved. Call it after the video and modules are ready.
    pub fn new(
        engine: Engine,
        folder: PathBuf,
        log_file: Option<PathBuf>,
        saved: Saved,
        plugins: Plugins,
    ) -> Self {
        let mut app = Self {
            form: None,
            hotkeys: Hotkeys::new(),
            gpus: engine.core().gpus(),
            plugins,
            hardware_test: None,
            benchmark: None,
            computer_watch: FrameWatch::default(),
            network_watch: FrameWatch::default(),
            told_slow: [false; 2],
            lost: BTreeMap::new(),
            displays: None,
            keep_awake: KeepAwake::new("TwinFrame Studio streams or records"),
            disk: DiskWatch::default(),
            lacking_files: BTreeSet::new(),
            pictures: Vec::new(),
            last_picture: PathBuf::new(),
            interacting: None,
            accounts: Accounts::default(),
            choices: source_choices(engine.core()),
            filter_kinds: engine.core().filter_kinds(),
            transition_kinds: engine.core().transition_kinds(),
            engine,
            model: saved.model,
            history: History::default(),
            last_edit: None,
            unsaved_since: None,
            settings: saved.settings,
            preferences: saved.preferences,
            folder,
            log_file,
            log: String::new(),
            saver: Saver::new(),
            is_unwritten: false,
            studio: None,
            editing: Layout::Horizontal,
            selected: None,
            copied: None,
            copied_item: None,
            copied_filters: Vec::new(),
            preview_sizes: [(1, 1); 2],
            zooms: [Zoom::default(); 2],
            drag: None,
            unplaced: Vec::new(),
            unfilled: Vec::new(),
            settings_checked: Instant::now(),
            levels: Levels::default(),
            message: None,
            message_count: 0,
            state: State::default(),
            state_changed: false,
            cpu: CpuMeter::new(),
            measures_costs: false,
            new_version: None,
            has_browser: false,
        };
        if app.settings.mode == twinframe_core::OutputMode::Vertical {
            app.editing = Layout::Vertical;
        }
        app.set_studio(app.preferences.studio);
        if let Some(problem) = saved.problem {
            app.tell(problem, true);
        }
        if let Some(name) = &app.plugins.crashed {
            let problem = format!(
                "The app closed while the plugin {name} started, so the plugin is off now. Update \
                 it, or turn it on again in Settings, App, Plugins."
            );
            app.tell(problem, true);
            app.save_preferences();
        }
        app.apply();
        if app.message.is_none() {
            app.tell_lacking_files();
        }
        app
    }

    pub fn core(&self) -> &Obs {
        self.engine.core()
    }

    pub fn form(&self) -> Option<&Form> {
        self.form.as_ref()
    }

    pub fn tell(&mut self, text: impl Into<String>, is_error: bool) {
        let text = text.into();
        if is_error {
            log::error(&text);
        } else if let Some(shown) = &self.message
            && shown.is_error
            && shown.since.elapsed() < ERROR_TIME
        {
            log::info(&text);
            return;
        }
        self.message_count += 1;
        self.message = Some(Message {
            id: self.message_count,
            text,
            is_error,
            suggestion: None,
            since: Instant::now(),
        });
    }

    pub fn handle(&mut self, command: Command) {
        if let Err(problem) = self.run(command) {
            self.tell(problem, true);
        }
    }

    fn run(&mut self, command: Command) -> Outcome {
        let scene = self.model.current().id;
        match command {
            Command::SelectScene { scene } => self.select_scene(scene),
            Command::SelectSceneAt { index } => {
                let scene = self.model.scenes().get(index).ok_or(ModelError::NoScene);
                let scene = scene.map_err(text)?.clone();
                if self.studio.is_some() {
                    self.put_on_air(scene);
                    return Ok(());
                }
                self.select_scene(scene.id)
            }
            Command::SelectPreviewAt { index } => {
                if self.studio.is_none() {
                    return Ok(());
                }
                let scene = self.model.scenes().get(index).ok_or(ModelError::NoScene);
                let scene = scene.map_err(text)?.id;
                self.select_scene(scene)
            }
            Command::SetStudio { on } => {
                self.set_studio(on);
                self.preferences.studio = on;
                self.save_preferences();
                Ok(())
            }
            Command::PutOnAir => {
                if self.studio.is_some() {
                    self.put_on_air(self.model.current().clone());
                }
                Ok(())
            }
            Command::ViewStudio { view } => {
                if let Some(studio) = &mut self.studio {
                    studio.view = view;
                    self.drag = None;
                    self.update_previews();
                }
                Ok(())
            }
            Command::AddScene { name } => self.open_new_scene(|model| model.add_scene(&name)),
            Command::DuplicateScene { scene } => {
                self.open_new_scene(|model| model.duplicate_scene(scene))
            }
            Command::MoveScene { scene, up } => {
                self.edit(None, |model| model.move_scene(scene, up))
            }
            Command::PlaceScene { scene, index } => {
                self.edit(None, |model| model.place_scene(scene, index))
            }
            Command::RenameScene { scene, name } => {
                self.edit(None, |model| model.rename_scene(scene, &name))
            }
            Command::RemoveScene { scene } => self.edit(None, |model| model.remove_scene(scene)),

            Command::EditLayout { layout } => {
                if self.editing != layout {
                    self.edit_layout(layout);
                    self.deselect();
                }
                Ok(())
            }
            Command::SelectItem { item } => {
                self.select(item);
                Ok(())
            }
            Command::ShowItem { scene, item } => {
                let layout = self.model.layout_of(scene, item).map_err(text)?;
                if scene != self.model.current().id {
                    self.select_scene(scene)?;
                }
                self.edit_layout(layout);
                self.select(Some(item));
                Ok(())
            }
            Command::AddSource {
                kind,
                label,
                link,
                in_corner,
            } => self.add_source(&kind, &label, link, in_corner),
            Command::ShowScene { scene, link } => self.show_scene(scene, link),
            Command::AddExisting { source, link } => {
                let layout = self.editing;
                let (mut added, mut linked) = (None, None);
                self.edit(None, |model| {
                    let item = model.add_item(scene, layout, source)?;
                    if link && !model.current().is_linked(source) {
                        linked = Some(model.link(scene, item)?);
                    }
                    added = Some(item);
                    Ok(())
                })?;
                self.fill_later(scene, added);
                self.fill_later(scene, linked);
                self.select(added);
                Ok(())
            }
            Command::RemoveItem { item } => self.edit(None, |model| model.remove_item(scene, item)),
            Command::RemoveSelected => match self.selected {
                Some(item) => self.edit(None, |model| model.remove_item(scene, item)),
                None => Ok(()),
            },
            Command::Link { item } => {
                let mut linked = None;
                self.edit(None, |model| {
                    linked = Some(model.link(scene, item)?);
                    Ok(())
                })?;
                self.fill_later(scene, linked);
                Ok(())
            }
            Command::Unlink { item } => {
                let id = self.model.item(scene, item).map_err(text)?.1.source;
                let has_audio = self.engine.source(id).is_some_and(obs::Source::has_audio);
                self.edit(None, |model| {
                    let copy = model.unlink(scene, item)?;
                    // Both layouts share the sound, so it would be heard twice.
                    if has_audio {
                        model.set_muted(copy, true)?;
                    }
                    Ok(())
                })?;
                self.select(Some(item));
                Ok(())
            }
            Command::SetGroup { item, group } => self.edit(None, |model| match group {
                Some(group) => model.join_bundle(scene, item, group),
                None => model.leave_bundle(scene, item),
            }),
            Command::AddGroup { item } => {
                let mut added = None;
                self.edit(None, |model| {
                    added = Some(model.make_bundle(scene, item, "Group")?);
                    Ok(())
                })?;
                self.select(added);
                Ok(())
            }
            Command::Ungroup { group } => {
                self.edit(None, |model| model.dissolve_bundle(scene, group))
            }
            Command::RenameGroup { group, name } => {
                self.edit(None, |model| model.rename_bundle(scene, group, &name))
            }
            Command::SetVisible { item, on } => {
                self.edit(None, |model| model.set_visible(scene, item, on))
            }
            Command::SetLocked { item, on } => {
                self.edit(None, |model| model.set_locked(scene, item, on))
            }
            Command::Reorder { item, to } => {
                self.edit(None, |model| model.reorder(scene, item, to))
            }
            Command::PlaceBeside {
                item,
                other,
                in_front,
            } => self.edit(None, |model| {
                model.place_beside(scene, item, other, in_front)
            }),
            Command::SetRect { item, rect } => {
                let key = Some(format!("rect {}", item.0));
                match self.bundle_box(item) {
                    Some((_, from)) => {
                        let to = same_shape(from, rect);
                        self.edit(key, |model| model.place_bundle(scene, item, from, to))
                    }
                    None => self.edit(key, |model| model.set_rect(scene, item, rect)),
                }
            }
            Command::SetCrop { item, crop } => {
                let key = format!("crop {}", item.0);
                self.edit(Some(key), |model| model.set_crop(scene, item, crop))
            }
            Command::SetRotation { item, degrees } => {
                let key = format!("rotation {}", item.0);
                self.edit(Some(key), |model| model.set_rotation(scene, item, degrees))
            }
            Command::SetItemTransition {
                item,
                show,
                kind,
                duration_ms,
            } => {
                let kind = kind.map(|kind| self.known_kind(&kind)).transpose()?;
                self.edit(None, |model| {
                    let (_, old) = model.item(scene, item)?;
                    let old = if show { &old.appear } else { &old.vanish };
                    let transition = kind.map(|kind| changed(old.as_ref(), kind, duration_ms));
                    model.set_item_transition(scene, item, show, transition)
                })
            }
            Command::SetFlip { item, flip } => {
                self.edit(None, |model| model.set_flip(scene, item, flip))
            }
            Command::Centre { item } => self.centre(item),
            Command::CopyItem { item } => {
                self.copied_item = Some(self.model.copy_item(scene, item).map_err(text)?);
                Ok(())
            }
            Command::CopySelected => {
                // A group cannot be copied.
                let copied = self.selected.map(|item| self.model.copy_item(scene, item));
                if let Some(Ok(copied)) = copied {
                    self.copied_item = Some(copied);
                }
                Ok(())
            }
            Command::PasteItem { separate } => self.paste_item(separate),
            Command::CopyFilters { source } => {
                let source = self.model.sources().get(&source);
                self.copied_filters = source
                    .ok_or(ModelError::NoSource)
                    .map_err(text)?
                    .filters
                    .clone();
                Ok(())
            }
            Command::PasteFilters { source } => {
                let copied = self.copied_filters.clone();
                self.edit(None, |model| model.paste_filters(source, &copied))
            }
            Command::CopyPlace { item } => {
                self.copied = Some(self.model.item(scene, item).map_err(text)?.1.place());
                Ok(())
            }
            Command::PastePlace { item } => match self.copied {
                Some(copied) => self.edit(None, |model| model.place_like(scene, item, &copied)),
                None => Ok(()),
            },
            Command::Fill { item } => self.enlarge(item, true),
            Command::Fit { item } => self.enlarge(item, false),
            Command::Nudge { .. } if self.preferences.previews_locked => Ok(()),
            Command::Nudge { dx, dy } => self.nudge(dx, dy),
            Command::CreateVertical { replace } => self.create_vertical(replace),
            Command::RenameSource { source, name } => {
                self.edit(None, |model| model.rename_source(source, &name))
            }

            Command::OpenForm { source } => {
                self.open_form(Target::Source(source));
                Ok(())
            }
            Command::OpenFilter { source, filter } => {
                self.open_form(Target::Filter(source, filter));
                Ok(())
            }
            Command::OpenNamed { name } => {
                let mut sources = self.model.sources().iter();
                let found = sources.find(|(_, source)| source.name == name);
                let (&source, _) = found.ok_or("There is no source with this name.")?;
                self.open_form(Target::Source(source));
                Ok(())
            }
            Command::OpenTransition => {
                self.open_form(Target::Transition);
                Ok(())
            }
            Command::CloseForm => {
                self.form = None;
                Ok(())
            }
            Command::SetField { name, value } => self.set_field(&name, value),
            Command::PressField { name } => self.press_field(&name),

            Command::AddFilter {
                source,
                kind,
                label,
            } => {
                let kind = self.known_kind(&kind)?;
                let mut added = None;
                self.edit(None, |model| {
                    added = Some(model.add_filter(source, &label, &kind)?);
                    Ok(())
                })?;
                if let Some(filter) = added {
                    self.open_form(Target::Filter(source, filter));
                }
                Ok(())
            }
            Command::RemoveFilter { source, filter } => {
                self.edit(None, |model| model.remove_filter(source, filter))
            }
            Command::MoveFilterUp { source, filter } => {
                self.edit(None, |model| model.move_filter_up(source, filter))
            }
            Command::SetFilterEnabled { source, filter, on } => {
                self.edit(None, |model| model.set_filter_enabled(source, filter, on))
            }
            Command::SetTransition { kind, duration_ms } => {
                let kind = self.known_kind(&kind)?;
                self.edit(None, |model| {
                    let old = model.transition_to(model.current());
                    let transition = changed(Some(old), kind, duration_ms);
                    set_transition(model, transition)
                })
            }
            Command::SetOwnTransition { on } => self.edit(None, |model| {
                let own = on.then(|| model.transition_to(model.current()).clone());
                model.set_scene_transition(scene, own)
            }),

            Command::AddGlobalAudio { kind, label } => {
                let kind = self.known_kind(&kind)?;
                self.edit(None, |model| {
                    model.add_global_audio(&label, &kind).map(|_| ())
                })
            }
            Command::RemoveGlobalAudio { source } => {
                self.edit(None, |model| model.remove_global_audio(source))
            }
            Command::SetVolume { source, volume } => {
                let key = format!("volume {}", source.0);
                self.edit(Some(key), |model| model.set_volume(source, volume))
            }
            Command::SetMuted { source, on } => {
                self.edit(None, |model| model.set_muted(source, on))
            }
            Command::SetSyncOffset { source, ms } => {
                let key = format!("offset {}", source.0);
                self.edit(Some(key), |model| model.set_sync_offset(source, ms))
            }
            Command::SetTrack { source, track, on } => {
                self.edit(None, |model| model.set_track(source, track, on))
            }
            Command::SetMonitored { source, on } => {
                self.edit(None, |model| model.set_monitored(source, on))
            }

            Command::Undo => self.travel(History::undo, "undo"),
            Command::Redo => self.travel(History::redo, "redo"),

            Command::GoLive => self.go_live(),
            Command::EndLive => {
                self.accounts.stop_preparing(None);
                self.stop_all(|id| matches!(id, OutputId::Stream(_)));
                Ok(())
            }
            Command::StartStream { destination } => self.start_stream(destination),
            Command::StopStream { destination } => {
                self.stop_stream(destination);
                Ok(())
            }
            Command::StartRecording => self.start_recording(),
            Command::StopRecording => {
                self.stop_all(|id| matches!(id, OutputId::Recording(_)));
                Ok(())
            }
            Command::RecordLayout { layout, on: true } => self.record(layout),
            Command::RecordLayout { layout, on: false } => {
                self.engine.stop(OutputId::Recording(layout));
                Ok(())
            }
            Command::PauseRecording { on } => self.engine.pause_recordings(on).map_err(text),
            Command::SplitRecording => {
                if !self.engine.split_recordings() {
                    return Err(text(OutputError::NotRecording));
                }
                self.tell("The recording goes on in a new file.", false);
                Ok(())
            }
            Command::AddChapter { name } => {
                if !self.engine.add_chapter(&name) {
                    return Err(text(OutputError::NotRecording));
                }
                self.tell("Chapter added.", false);
                Ok(())
            }
            Command::StartReplay => self.start_replay(),
            Command::StopReplay => {
                self.stop_all(|id| matches!(id, OutputId::Replay(_)));
                Ok(())
            }
            Command::SaveReplay => self.save_replay(),
            Command::TakeScreenshot { name } => self.take_pictures(name.as_deref()),
            Command::Interact { source } => {
                self.interacting = Some(source);
                Ok(())
            }
            Command::StartCamera { layout } => self.start_camera(layout.unwrap_or(self.editing)),
            Command::StopCamera => {
                self.stop_all(|id| matches!(id, OutputId::Camera(_)));
                Ok(())
            }

            Command::SignIn { platform } => self.sign_in(platform),
            Command::CancelSignIn => {
                self.cancel_sign_in();
                Ok(())
            }
            Command::SignOut { platform } => {
                self.sign_out(platform);
                Ok(())
            }
            Command::SetClient {
                platform,
                id,
                secret,
            } => self.set_client(platform, &id, &secret),
            Command::LoadUpcoming { platform } => {
                self.load_upcoming(platform);
                Ok(())
            }
            Command::PickUpcoming {
                platform,
                id,
                destination,
            } => self.pick_upcoming(platform, &id, destination),
            Command::UnpickUpcoming { destination } => {
                self.unpick_upcoming(destination);
                Ok(())
            }
            Command::SaveDetails { details } => {
                self.save_details(details);
                Ok(())
            }
            Command::SendDetails => self.send_details(),
            Command::ScheduleStream { time } => {
                self.schedule_stream(time);
                Ok(())
            }
            Command::FindCategories { platform, text } => {
                self.find_categories(platform, text);
                Ok(())
            }
            Command::LoadChannels => {
                self.load_channels();
                Ok(())
            }

            Command::SaveSettings { settings, keys } => self.save_settings(settings, &keys),
            Command::SetRecordingFolder { folder } => {
                let settings = Settings {
                    recording_folder: Some(folder),
                    ..self.settings.clone()
                };
                self.save_settings(settings, &[])
            }
            Command::SetVideo { quality, fps } => {
                let mut settings = self.settings.clone();
                settings.horizontal.quality = quality.unwrap_or(settings.horizontal.quality);
                settings.fps = fps.unwrap_or(settings.fps);
                self.save_settings(settings, &[])
            }
            Command::FinishSetup => {
                self.preferences.setup_done = true;
                self.save_preferences();
                Ok(())
            }
            Command::StartHardwareTest => {
                self.require_no_test()?;
                if self.engine.any_running() {
                    return Err("Stop your stream and recording first.".into());
                }
                self.hardware_test = Some(HardwareTest::new(&self.settings));
                Ok(())
            }
            Command::EndHardwareTest { apply } => self.end_hardware_test(apply),
            Command::StartBenchmark { minutes } => {
                self.require_no_test()?;
                if self.engine.any_running() {
                    return Err("Stop your stream and recording first.".into());
                }
                let length = Duration::from_secs(60 * u64::from(minutes.clamp(1, 240)));
                let test = Benchmark::start(&mut self.engine, &self.settings, length);
                self.benchmark = Some(test.map_err(text)?);
                Ok(())
            }
            Command::EndBenchmark => {
                self.benchmark = None;
                hardware_test::stop(&mut self.engine);
                Ok(())
            }
            Command::UseLighterSettings => {
                self.message = None;
                let lighter = self.settings.lighter();
                let lighter = lighter.ok_or("These are already the lightest settings.")?;
                self.tell(
                    format!(
                        "From the next stream or recording on: {}.",
                        lighter.quality_name()
                    ),
                    false,
                );
                self.save_settings(lighter, &[])
            }
            Command::SetPlugin { name, on } => {
                if on {
                    self.preferences.plugins_off.remove(&name);
                } else {
                    self.preferences.plugins_off.insert(name);
                }
                self.save_preferences();
                Ok(())
            }
            Command::SetGpu { number } => {
                self.preferences.gpu = number;
                self.save_preferences();
                self.tell(
                    "The other graphics card is used from the next start.",
                    false,
                );
                Ok(())
            }
            Command::SetSafeMode { on } => {
                self.preferences.safe_mode = on;
                self.save_preferences();
                Ok(())
            }
            Command::LookForUpdates { on } => {
                self.preferences.look_for_updates = on;
                self.save_preferences();
                Ok(())
            }
            Command::FoundRelease { name } => {
                self.new_version =
                    is_newer(&name, VERSION).then(|| name.trim_start_matches('v').to_owned());
                if let Some(version) = &self.new_version {
                    log::info(&format!("version {version} is available"));
                }
                Ok(())
            }
            Command::SetLook(look) => {
                self.preferences.look = look.checked();
                self.save_preferences();
                Ok(())
            }
            Command::MeasureCosts { on } => {
                self.measures_costs = on;
                self.core().measure_costs(on);
                Ok(())
            }
            Command::SetCompact { on } => {
                self.preferences.compact = on;
                self.save_preferences();
                Ok(())
            }
            Command::AddPage { name, address } => {
                let id = self.preferences.last_page_id + 1;
                let page = WebPage::new(id, &name, &address)
                    .ok_or("This is not the address of a web page.")?;
                self.preferences.last_page_id = id;
                self.preferences.pages.push(page);
                self.save_preferences();
                Ok(())
            }
            Command::RemovePage { id } => {
                self.preferences.pages.retain(|page| page.id != id);
                self.save_preferences();
                Ok(())
            }
            Command::SetPanels(panels) => {
                self.preferences.panels = panels;
                self.save_preferences();
                Ok(())
            }
            Command::SaveWindow { state } => {
                self.preferences.window = state;
                self.save_preferences();
                Ok(())
            }
            Command::PausePreviews { on } => {
                self.preferences.previews_paused = on;
                self.save_preferences();
                Ok(())
            }
            Command::LockPreviews { on } => {
                self.preferences.previews_locked = on;
                self.drag = None;
                self.save_preferences();
                Ok(())
            }
            Command::ZoomPreview { layout, by, at } => {
                let layout = layout.unwrap_or(self.editing);
                let size = self.preview_sizes[layout as usize];
                let at = at.unwrap_or((size.0 as f32 / 2.0, size.1 as f32 / 2.0));
                self.set_zoom(layout, |zoom| {
                    zoom.zoomed(by, at, layout.canvas_size(), size)
                });
                Ok(())
            }
            Command::MovePreview { layout, by } => {
                let size = self.preview_sizes[layout as usize];
                self.set_zoom(layout, |zoom| zoom.moved(by, layout.canvas_size(), size));
                Ok(())
            }
            // The session has asked the plugins already.
            Command::SavePlugins => Ok(()),
            Command::OpenCollection { name } => self.open_collection(name),
            Command::ImportCollection { file } => self.import_collection(&file),
            Command::ImportProfile { file } => self.import_profile(&file),
            Command::ExportCollection { file } => self.export_collection(&file),
            Command::RenameCollection { name } => self.rename_file(COLLECTIONS, name),
            Command::RenameProfile { name } => self.rename_file(PROFILES, name),
            Command::DeleteCollection { name } => self.delete_file(COLLECTIONS, &name),
            Command::DeleteProfile { name } => self.delete_file(PROFILES, &name),
            Command::OpenProfile { name } => self.open_profile(name),
            Command::SetHotkey { action, press } => {
                let keys = press.map(|press| {
                    let is_mac = cfg!(target_os = "macos");
                    Shortcut::from_qt(press.key, press.modifiers, is_mac)
                        .ok_or("This key cannot be a shortcut. Choose another one.")
                });
                self.set_hotkey(action, keys.transpose()?)
            }
            Command::PauseHotkeys { on } => {
                self.hotkeys.paused = on;
                self.apply();
                Ok(())
            }
            Command::ReadLog => {
                self.log = match &self.log_file {
                    Some(file) => log::read_end(file).map_err(text)?,
                    None => "There is no log file, because its folder is not writable.".into(),
                };
                Ok(())
            }
            Command::DismissMessage => {
                self.message = None;
                Ok(())
            }
        }
    }

    /// Changes the model and `libobs`, and remembers the old model for undo.
    /// Edits with the same key in a row, such as from a slider, count as one.
    fn edit(
        &mut self,
        key: Option<String>,
        change: impl FnOnce(&mut Collection) -> Result<(), ModelError>,
    ) -> Outcome {
        let before = self.model.clone();
        if let Err(error) = change(&mut self.model) {
            self.model = before;
            return Err(text(error));
        }
        if self.model == before {
            return Ok(());
        }
        let now = Instant::now();
        let continues = matches!(
            (&self.last_edit, &key),
            (Some((last, time)), Some(key)) if last == key && now - *time < SAME_EDIT
        );
        if continues {
            self.history.extend(&self.model);
        } else {
            self.history.record(before, &self.model);
        }
        self.last_edit = key.map(|key| (key, now));
        self.model_changed();
        Ok(())
    }

    pub fn apply(&mut self) {
        self.hotkeys
            .apply(self.engine.core(), &self.preferences, &self.model);
        // First, so that a push-to-talk microphone is never heard too early.
        self.engine.set_silent(self.hotkeys.silent(&self.model));
        self.engine.apply(&self.model);
        self.form.take_if(|form| {
            let live = form.target.live(&self.engine);
            live.is_none_or(|live| live.as_ptr().cast_const().cast() != form.owner)
        });
        self.update_previews();
    }

    /// The scene that viewers see. It can be deleted while it is on air.
    pub fn on_air(&self) -> SceneId {
        let studio = self.studio.as_ref();
        studio.map_or(self.model.current().id, |studio| studio.on_air.id)
    }

    fn set_studio(&mut self, on: bool) {
        match (on, &self.studio) {
            (true, None) => self.put_on_air(self.model.current().clone()),
            (false, Some(_)) => {
                // Viewers keep the scene that they see. Fails if it is deleted.
                let _ = self.model.select(self.on_air());
                self.studio = None;
                self.engine.hold(None);
                self.drag = None;
                self.model_changed();
            }
            _ => {}
        }
    }

    fn put_on_air(&mut self, scene: Scene) {
        self.engine.hold(Some(scene.clone()));
        let view = match &self.studio {
            Some(studio) if studio.view == StudioView::Edited => StudioView::Edited,
            _ => StudioView::Beside,
        };
        self.studio = Some(Studio {
            on_air: scene,
            view,
        });
        self.apply();
    }

    /// Whoever chooses a scene wants to see it.
    fn view_edited(&mut self) {
        if let Some(studio) = &mut self.studio
            && studio.view == StudioView::OnAir
        {
            studio.view = StudioView::Edited;
        }
    }

    /// Whether a preview shows the other layout, the edited one, as it is on air.
    fn is_mirror(&self, preview: Layout) -> bool {
        let view = self.studio.as_ref().map(|studio| studio.view);
        view == Some(StudioView::Beside) && preview != self.editing
    }

    fn edit_layout(&mut self, layout: Layout) {
        if self.editing != layout {
            self.editing = layout;
            self.update_previews();
        }
    }

    /// Whether a preview shows what is on air while another scene is edited. It
    /// is then only for looking.
    fn shows_air(&self, preview: Layout) -> bool {
        self.studio
            .as_ref()
            .is_some_and(|studio| match studio.view {
                StudioView::Beside => self.is_mirror(preview),
                StudioView::Edited => false,
                StudioView::OnAir => true,
            })
    }

    /// Lets the previews show the edited scene in Studio Mode, and what is on
    /// air otherwise.
    fn update_previews(&self) {
        let studio = self.studio.as_ref();
        for (preview, display) in Layout::ALL.into_iter().zip(self.displays.iter().flatten()) {
            let is_mirror = self.is_mirror(preview);
            let layout = if is_mirror { self.editing } else { preview };
            let is_edited = studio.is_some() && !self.shows_air(preview);
            let scene = self.engine.scene(self.model.current().id, layout);
            display.set_canvas(self.engine.canvas(layout));
            display.set_scene(scene.filter(|_| is_edited));
            let zoom = self.zooms[preview as usize];
            display.set_zoom(if is_mirror { Zoom::default() } else { zoom });
        }
    }

    fn model_changed(&mut self) {
        self.apply();
        self.unsaved_since.get_or_insert_with(Instant::now);
        let scene = self.model.current().id;
        if let Some(item) = self.selected
            && self.model.layout_of(scene, item) != Ok(self.editing)
        {
            self.deselect();
        }
    }

    /// Undo and redo are about the layout that is edited (EDT-06). They never
    /// change the scene that viewers see.
    fn travel(
        &mut self,
        step: fn(&mut History, Layout, &mut Collection) -> bool,
        name: &str,
    ) -> Outcome {
        let shown = self.model.current().id;
        if !step(&mut self.history, self.editing, &mut self.model) {
            let layout = match self.editing {
                Layout::Horizontal => "horizontal",
                Layout::Vertical => "vertical",
            };
            self.tell(
                format!("There is nothing to {name} in the {layout} layout."),
                false,
            );
            return Ok(());
        }
        // Fails if the scene does not exist in that version.
        let _ = self.model.select(shown);
        self.last_edit = None;
        // It would be recorded as a change from the version before this step.
        self.drag = None;
        self.model_changed();
        self.find_lacking_files();
        if let Some(form) = &self.form {
            self.open_form(form.target);
        }
        Ok(())
    }

    fn set_hotkey(&mut self, action: Action, keys: Option<Shortcut>) -> Outcome {
        match action {
            Action::App(action) => {
                match keys {
                    Some(keys) => self.preferences.hotkeys.insert(action, keys),
                    None => self.preferences.hotkeys.remove(&action),
                };
                self.save_preferences();
                self.apply();
                Ok(())
            }
            Action::Scene(scene) => self.edit(None, |model| model.set_scene_hotkey(scene, keys)),
            Action::Sound(source, action) => {
                self.edit(None, |model| model.set_sound_hotkey(source, action, keys))
            }
        }
    }

    /// Does what the shortcuts ask that were pressed. Returns whether the
    /// interface has something new to show.
    fn run_hotkeys(&mut self) -> bool {
        let pressed = self.hotkeys.poll();
        self.engine.set_silent(self.hotkeys.silent(&self.model));
        for &action in &pressed {
            let command = match action {
                Action::App(AppAction::GoLive) => Command::GoLive,
                Action::App(AppAction::EndLive) => Command::EndLive,
                Action::App(AppAction::Record) => {
                    if self.is_running(|id| matches!(id, OutputId::Recording(_))) {
                        Command::StopRecording
                    } else {
                        Command::StartRecording
                    }
                }
                Action::App(AppAction::PauseRecording) => Command::PauseRecording {
                    on: !self.is_recording_paused(),
                },
                Action::App(AppAction::SplitRecording) => Command::SplitRecording,
                Action::App(AppAction::AddChapter) => Command::AddChapter {
                    name: String::new(),
                },
                Action::App(AppAction::Camera) => {
                    if self.is_running(|id| matches!(id, OutputId::Camera(_))) {
                        Command::StopCamera
                    } else {
                        Command::StartCamera { layout: None }
                    }
                }
                Action::App(AppAction::Studio) => Command::SetStudio {
                    on: self.studio.is_none(),
                },
                Action::App(AppAction::PutOnAir) => Command::PutOnAir,
                Action::App(AppAction::SaveReplay) => Command::SaveReplay,
                Action::App(AppAction::Screenshot) => Command::TakeScreenshot { name: None },
                Action::Scene(scene) => Command::SelectScene { scene },
                Action::Sound(source, SoundAction::Mute) => {
                    let Some(sound) = self.model.sources().get(&source) else {
                        continue;
                    };
                    let on = !sound.muted;
                    Command::SetMuted { source, on }
                }
                Action::Sound(_, SoundAction::PushToTalk | SoundAction::PushToMute) => continue,
            };
            self.handle(command);
        }
        !pressed.is_empty()
    }

    fn select_scene(&mut self, scene: twinframe_core::SceneId) -> Outcome {
        self.model.select(scene).map_err(text)?;
        self.view_edited();
        // Scenes can share a transition but not its settings.
        self.form.take_if(|form| form.target == Target::Transition);
        self.model_changed();
        Ok(())
    }

    fn deselect(&mut self) {
        self.selected = None;
        self.form = None;
    }

    fn select(&mut self, item: Option<ItemId>) {
        let scene = self.model.current().id;
        let found = item.and_then(|id| Some((id, self.model.layout_of(scene, id).ok()?)));
        let Some((id, layout)) = found else {
            return self.deselect();
        };
        self.edit_layout(layout);
        self.selected = Some(id);
        let Ok((_, item)) = self.model.item(scene, id) else {
            // A group has no settings of its own.
            self.form = None;
            return;
        };
        let target = Target::Source(item.source);
        if self.form.as_ref().is_none_or(|form| form.target != target) {
            self.open_form(target);
        }
    }

    /// Only kinds that are offered, or that the collection already uses.
    fn known_kind(&self, kind: &str) -> Result<String, String> {
        if self.core().has_source_kind(kind) {
            Ok(kind.into())
        } else {
            Err("This kind of source is not available on this computer.".into())
        }
    }

    fn add_source(&mut self, kind: &str, label: &str, link: bool, in_corner: bool) -> Outcome {
        let kind = self.known_kind(kind)?;
        let (scene, layout) = (self.model.current().id, self.editing);
        let (mut added, mut linked) = (None, None);
        self.edit(None, |model| {
            let item = model.add_source(scene, layout, label, &kind, Map::new())?;
            if link {
                linked = Some(model.link(scene, item)?);
            }
            added = Some(item);
            if in_corner {
                for item in [added, linked].into_iter().flatten() {
                    let rect = Rect::corner(model.layout_of(scene, item)?);
                    model.set_rect(scene, item, rect)?;
                }
            }
            Ok(())
        })?;
        self.fill_later(scene, added);
        self.fill_later(scene, linked);
        self.select(added);
        Ok(())
    }

    fn open_new_scene(
        &mut self,
        add: impl FnOnce(&mut Collection) -> Result<SceneId, ModelError>,
    ) -> Outcome {
        self.edit(None, |model| {
            let scene = add(model)?;
            model.select(scene)
        })?;
        self.view_edited();
        self.update_previews();
        self.deselect();
        Ok(())
    }

    fn paste_item(&mut self, separate: bool) -> Outcome {
        let Some(copied) = self.copied_item.clone() else {
            return Ok(());
        };
        let (scene, layout) = (self.model.current().id, self.editing);
        let mut added = None;
        self.edit(None, |model| {
            added = Some(model.paste_item(scene, layout, &copied, separate)?);
            Ok(())
        })?;
        if copied.layout() != layout {
            self.fill_later(scene, added);
        }
        self.select(added);
        Ok(())
    }

    fn show_scene(&mut self, shown: SceneId, link: bool) -> Outcome {
        let (scene, layout) = (self.model.current().id, self.editing);
        let mut added = None;
        self.edit(None, |model| {
            let item = model.add_scene_item(scene, layout, shown)?;
            if link {
                model.link(scene, item)?;
            }
            added = Some(item);
            Ok(())
        })?;
        self.select(added);
        Ok(())
    }

    /// Lets a new item in the vertical layout fill it, once its size is known.
    fn fill_later(&mut self, scene: SceneId, item: Option<ItemId>) {
        self.unfilled.extend(item.map(|item| (scene, item)));
    }

    /// Cuts the sides of new items that have the shape of the horizontal layout,
    /// such as a camera, so that they fill the vertical one. Those that the user
    /// changed meanwhile stay as they are.
    fn fill_new(&mut self) {
        let mut filled = false;
        let (engine, model) = (&self.engine, &mut self.model);
        self.unfilled.retain(|&(scene, id)| {
            let Ok((Layout::Vertical, item)) = model.item(scene, id) else {
                return false;
            };
            if item.rect != Rect::full(Layout::Vertical) || item.crop != Crop::default() {
                return false;
            }
            let size = engine.source(item.source).map_or((0, 0), obs::Source::size);
            if size.0 == 0 || size.1 == 0 {
                return true;
            }
            if fills(Layout::Horizontal, size) {
                let place = Place {
                    crop: crop_to_fill(size, item.crop, item.rect),
                    ..item.place()
                };
                filled |= model.set_place_locked(scene, id, &place).is_ok();
            }
            false
        });
        if filled {
            self.model_changed();
        }
    }

    fn create_vertical(&mut self, replace: bool) -> Outcome {
        let scene = self.model.current().id;
        let engine = &self.engine;
        let look = |item: &Item, source: &twinframe_core::Source| {
            let is = |kinds: &[&str]| kinds.iter().any(|kind| source.kind.contains(kind));
            Seen {
                sizes: Layout::ALL.map(|layout| picture_size(engine, item, source, layout)),
                role: if is(&["image_source", "slideshow", "color_source"]) {
                    Role::Still
                } else if is(&["dshow", "v4l2", "avcapture"]) {
                    Role::Camera
                } else if is(&["browser_source"]) {
                    Role::Page
                } else {
                    Role::Other
                },
            }
        };
        let mut changed = self.model.clone();
        changed
            .create_vertical(scene, replace, look)
            .map_err(text)?;
        self.edit(None, |model| {
            *model = changed;
            Ok(())
        })
    }

    fn open_form(&mut self, target: Target) {
        // Otherwise the page would mix the place of the selected item with the
        // settings of something else, such as a sound of the mixer.
        let item = self.selected;
        let item = item.and_then(|item| self.model.item(self.model.current().id, item).ok());
        let is_selected = item.is_some_and(|(_, item)| match target {
            Target::Source(source) | Target::Filter(source, _) => item.source == source,
            Target::Transition => false,
        });
        if !is_selected {
            self.selected = None;
        }
        self.form = target.live(&self.engine).and_then(|live| {
            Some(Form {
                target,
                properties: live.properties()?,
                owner: live.as_ptr().cast(),
            })
        });
    }

    fn set_field(&mut self, name: &str, value: Value) -> Outcome {
        let Some(target) = self.form.as_ref().map(|form| form.target) else {
            return Ok(());
        };
        self.edit(Some(format!("field {target:?} {name}")), |model| {
            let settings = target.settings(model).ok_or(ModelError::NoSource)?;
            let mut settings = settings.clone();
            settings.insert(name.into(), value);
            target.set_settings(model, settings)
        })?;
        self.form_reacts(|form, source| form.changed(name, &source.settings()));
        self.find_lacking_files();
        Ok(())
    }

    fn press_field(&mut self, name: &str) -> Outcome {
        self.form_reacts(|form, source| form.press(name, source));
        Ok(())
    }

    /// Lets the plugin react to its form, and takes over what it changed.
    fn form_reacts(&mut self, react: impl FnOnce(&Properties, &obs::Source) -> bool) {
        let Some(form) = &self.form else { return };
        let Some(source) = form.target.live(&self.engine) else {
            return;
        };
        react(&form.properties, source);
        let settings = serde_json::from_str::<Map<String, Value>>(&source.settings().to_json());
        let target = form.target;
        if let Ok(settings) = settings
            && target.settings(&self.model) != Some(&settings)
            && target.set_settings(&mut self.model, settings).is_ok()
        {
            self.model_changed();
        }
    }

    // Mouse editing (EDT-01).

    pub fn preview_resized(&mut self, layout: Layout, width: u32, height: u32) {
        self.preview_sizes[layout as usize] = (width.max(1), height.max(1));
        if let Some(displays) = &self.displays {
            displays[layout as usize].resize(width, height);
        }
    }

    /// Starts drawing the previews.
    pub fn show_in(&mut self, displays: [Display; 2]) {
        self.displays = Some(displays);
        // The app can start in Studio Mode.
        self.update_previews();
    }

    pub fn preview_shown(&self, layout: Layout, shown: bool) {
        if let Some(displays) = &self.displays {
            displays[layout as usize].set_enabled(shown);
        }
    }

    fn set_zoom(&mut self, layout: Layout, change: impl FnOnce(Zoom) -> Zoom) {
        if self.is_mirror(layout) {
            return;
        }
        let zoom = &mut self.zooms[layout as usize];
        *zoom = change(*zoom);
        if let Some(displays) = &self.displays {
            displays[layout as usize].set_zoom(*zoom);
        }
    }

    /// The canvas position of a window position, and canvas pixels per window
    /// pixel.
    fn on_canvas(&self, layout: Layout, (x, y): Point) -> (Point, f32) {
        let canvas = layout.canvas_size();
        let index = layout as usize;
        let view = self.zooms[index].view(canvas, self.preview_sizes[index]);
        let scale = canvas.0 as f32 / view.width.max(1) as f32;
        let point = ((x - view.x as f32) * scale, (y - view.y as f32) * scale);
        (point, scale)
    }

    /// The items of a layout as they are drawn, from back to front.
    fn boxes(&self, layout: Layout, wanted: impl Fn(&Item) -> bool) -> Vec<ItemBox> {
        let items = &self.model.current().group(layout).items;
        let shown = items.iter().filter(|item| wanted(item));
        shown.map(|item| self.item_box(layout, item)).collect()
    }

    fn item_box(&self, layout: Layout, item: &Item) -> ItemBox {
        let source = &self.model.sources()[&item.source];
        let size = picture_size(&self.engine, item, source, layout);
        ItemBox {
            id: item.id,
            rect: picture_rect(item.rect, size, item.crop),
            rotation: item.rotation,
        }
    }

    /// The layout of a group in the current scene, and the box around its items
    /// on the canvas. None for a single item.
    pub fn bundle_box(&self, id: ItemId) -> Option<(Layout, Rect)> {
        let current = self.model.current();
        let (layout, _) = self.model.bundle(current.id, id).ok()?;
        let boxes = self.boxes(layout, |item| item.bundle == Some(id));
        Some((layout, ItemBox::around(id, &boxes)?.rect))
    }

    /// Finds what the mouse takes. An item of a group stands for the whole
    /// group, unless the user selected one of its items in the list.
    fn grab(&self, layout: Layout, point: Point, reach: f32) -> Option<Grab> {
        let group = self.model.current().group(layout);
        let mut boxes = self.boxes(layout, |item| {
            group.is_shown(item) && !group.is_locked(item)
        });
        let whole = |id: ItemId| {
            let is_free = |item: &Item| !group.is_locked(item);
            let (_, rect) = self.bundle_box(id)?;
            group.members(id).all(is_free).then_some(ItemBox {
                id,
                rect,
                rotation: 0.0,
            })
        };
        // At the back, so that its empty parts can be dragged too.
        boxes.splice(0..0, self.selected.and_then(whole));
        let grab = Grab::at(point, &boxes, self.selected, reach)?;
        let bundle_of = |id: ItemId| group.items.iter().find(|item| item.id == id)?.bundle;
        match bundle_of(grab.item) {
            Some(bundle) if self.selected.and_then(bundle_of) != Some(bundle) => {
                // None if one of its items is locked, which holds the others.
                Grab::at(point, &[whole(bundle)?], None, reach)
            }
            _ => Some(grab),
        }
    }

    /// Handles the mouse at a window position, in physical pixels.
    pub fn mouse(&mut self, layout: Layout, mouse: Mouse, position: Point, snap: bool) {
        if self.shows_air(layout) || self.preferences.previews_locked {
            return;
        }
        let (point, scale) = self.on_canvas(layout, position);
        match mouse {
            Mouse::Press => {
                self.edit_layout(layout);
                let grab = self.grab(layout, point, HANDLE_REACH * scale);
                self.select(grab.map(|grab| grab.item));
                self.drag = grab.map(|grab| Drag {
                    grab,
                    before: self.model.clone(),
                });
            }
            Mouse::Move => {
                let Some(drag) = &self.drag else { return };
                let snap = if snap { SNAP_DISTANCE * scale } else { 0.0 };
                let rect = drag.grab.drag(point, layout, snap);
                let (scene, item) = (self.model.current().id, drag.grab.item);
                let placed = match self.bundle_box(item) {
                    Some((_, from)) => self.model.place_bundle(scene, item, from, rect),
                    None => self.model.set_rect(scene, item, rect),
                };
                if placed.is_ok() {
                    self.engine.apply(&self.model);
                }
            }
            Mouse::Release => {
                if let Some(drag) = self.drag.take()
                    && drag.before != self.model
                {
                    self.history.record(drag.before, &self.model);
                    self.last_edit = None;
                    self.model_changed();
                }
            }
        }
    }

    fn nudge(&mut self, dx: f32, dy: f32) -> Outcome {
        match self.selected {
            Some(item) => self.shift(Some(format!("nudge {}", item.0)), item, dx, dy),
            None => Ok(()),
        }
    }

    /// Makes an item or a group as large as the picture: it covers all of it, or
    /// is whole.
    fn enlarge(&mut self, id: ItemId, covers: bool) -> Outcome {
        let scene = self.model.current().id;
        if let Some((layout, from)) = self.bundle_box(id) {
            let to = around_canvas(layout, from, covers);
            return self.edit(None, |model| model.place_bundle(scene, id, from, to));
        }
        let (layout, item) = self.model.item(scene, id).map_err(text)?;
        let source = &self.model.sources()[&item.source];
        let size = picture_size(&self.engine, item, source, layout);
        let place = item.place().enlarged(layout, size, covers);
        self.edit(None, |model| model.place_like(scene, id, &place))
    }

    fn centre(&mut self, item: ItemId) -> Outcome {
        let scene = self.model.current().id;
        let (layout, rect) = match self.bundle_box(item) {
            Some(bundle) => bundle,
            None => {
                let (layout, item) = self.model.item(scene, item).map_err(text)?;
                (layout, item.rect)
            }
        };
        let full = Rect::full(layout);
        let dx = (full.width - rect.width) / 2.0 - rect.x;
        let dy = (full.height - rect.height) / 2.0 - rect.y;
        self.shift(None, item, dx, dy)
    }

    /// Moves an item or a group.
    fn shift(&mut self, key: Option<String>, item: ItemId, dx: f32, dy: f32) -> Outcome {
        let scene = self.model.current().id;
        let bundle = self.bundle_box(item);
        self.edit(key, |model| {
            if let Some((_, from)) = bundle {
                let to = Rect {
                    x: from.x + dx,
                    y: from.y + dy,
                    ..from
                };
                return model.place_bundle(scene, item, from, to);
            }
            let mut rect = model.item(scene, item)?.1.rect;
            rect.x += dx;
            rect.y += dy;
            model.set_rect(scene, item, rect)
        })
    }

    fn update_outlines(&self) {
        let Some(displays) = &self.displays else {
            return;
        };
        for layout in Layout::ALL {
            let boxes = self.boxes(layout, |item| {
                self.selected == Some(item.id)
                    || self.selected == item.bundle && item.bundle.is_some()
            });
            let selected = match (self.selected, &boxes[..]) {
                (Some(id), [one]) if one.id == id => Some(*one),
                (Some(id), _) => ItemBox::around(id, &boxes),
                (None, _) => None,
            };
            let outline = selected.map(|item| Outline {
                rect: [item.rect.x, item.rect.y, item.rect.width, item.rect.height],
                rotation: item.rotation,
                line: 2.0,
            });
            displays[layout as usize].set_outline(outline.filter(|_| !self.shows_air(layout)));
        }
    }

    // Outputs.

    pub fn is_running(&self, wanted: impl Fn(OutputId) -> bool) -> bool {
        self.engine.output_status().any(|status| wanted(status.id))
    }

    fn stop_all(&mut self, wanted: impl Fn(OutputId) -> bool) {
        let running: Vec<_> = self.engine.output_status().map(|s| s.id).collect();
        for id in running.into_iter().filter(|&id| wanted(id)) {
            self.engine.stop(id);
        }
    }

    /// The test uses its own quality, and other outputs would disturb it.
    pub fn require_no_test(&self) -> Outcome {
        if self
            .hardware_test
            .as_ref()
            .is_some_and(HardwareTest::is_running)
        {
            return Err("Wait until the test of your computer is done.".into());
        }
        if self.benchmark.as_ref().is_some_and(Benchmark::is_running) {
            return Err("Stop the long test first, on the Performance page.".into());
        }
        Ok(())
    }

    fn end_hardware_test(&mut self, apply: bool) -> Outcome {
        let Some(test) = self.hardware_test.take() else {
            return Ok(());
        };
        hardware_test::stop(&mut self.engine);
        match test.result() {
            Some(settings) if apply => {
                // Other settings can have changed meanwhile.
                let settings = Settings {
                    fps: settings.fps,
                    low_end: settings.low_end,
                    horizontal: settings.horizontal.clone(),
                    vertical: settings.vertical.clone(),
                    ..self.settings.clone()
                };
                self.save_settings(settings, &[])
            }
            // Goes back to the quality of the settings, now or in `tick`.
            _ => self.engine.configure(&self.settings).map_err(text),
        }
    }

    /// Warns when the computer or the connection is too slow (LOW-04). Call it
    /// once a second.
    pub fn watch_frames(&mut self) {
        let is_real = |id| !matches!(id, OutputId::Test(_));
        if !self.is_running(is_real) {
            self.computer_watch.clear();
            self.network_watch.clear();
            self.told_slow = [false; 2];
            return;
        }
        let (lost, all) = self.engine.lost_frames();
        let computer = self.computer_watch.add(lost, all);
        let (dropped, sent) = self.engine.output_status().fold((0, 0), |sum, status| {
            (
                sum.0 + u64::from(status.dropped_frames),
                sum.1 + u64::from(status.total_frames),
            )
        });
        let network = self.network_watch.add(dropped, sent);
        if let (Some(share), false) = (computer, self.told_slow[0]) {
            self.told_slow[0] = true;
            self.tell(
                format!(
                    "Your computer cannot keep up: {:.0}% of the frames are lost. Close other \
                     programs, or use lighter settings.",
                    (share * 100.0).max(1.0)
                ),
                true,
            );
            let lighter = self.settings.lighter();
            if let Some(message) = &mut self.message {
                message.suggestion = lighter.map(|lighter| lighter.quality_name());
            }
        } else if network.is_some() && !self.told_slow[1] {
            self.told_slow[1] = true;
            self.tell(
                "Your internet connection is too slow for this stream. Choose a lower bitrate in \
                 Settings, or use a cable instead of Wi-Fi.",
                true,
            );
        }
    }

    /// Starts every destination that is switched on (ORI-01, ORI-10). A problem
    /// with one does not stop the others (ORI-11).
    fn go_live(&mut self) -> Outcome {
        self.require_no_test()?;
        // Signed in, but the settings were closed without Save.
        if self.settings.destinations.is_empty() && self.preferences.accounts.len() == 1 {
            let platform = self.preferences.accounts.keys().next().copied();
            if let Some(platform) = platform {
                self.use_account(platform, None)?;
            }
        }
        let streams = self.settings.streams();
        let destinations: Vec<_> = streams
            .filter(|d| d.enabled && self.settings.mode.includes(d.layout))
            .map(|d| d.id)
            .collect();
        if destinations.is_empty() {
            return Err(if self.settings.destinations.is_empty() {
                "Add a place to stream to in Settings first.".into()
            } else {
                "No channel is switched on for the layout that you stream. Switch one on in Settings."
                    .into()
            });
        }
        let mut problems = Vec::new();
        for id in destinations {
            if self.is_running(|other| other == OutputId::Stream(id)) {
                continue;
            }
            if let Err(problem) = self.start_stream(id) {
                let name = self.output_name(OutputId::Stream(id));
                problems.push(format!("{name}: {problem}"));
            }
        }
        if problems.is_empty() {
            Ok(())
        } else {
            Err(problems.join("\n"))
        }
    }

    fn start_stream(&mut self, destination: u64) -> Outcome {
        self.require_no_test()?;
        let entry = self.settings.stream(destination);
        if let Some(platform) = entry.as_ref().and_then(Destination::platform) {
            if !self.accounts.is_preparing(destination) {
                self.prepare_stream(destination, platform);
            }
            return Ok(());
        }
        let service = entry.map(|entry| entry.service);
        let channel = self.settings.channel_of(destination);
        let key = keys::load(channel.map_or(destination, |channel| channel.id)).unwrap_or_default();
        // Signed in, but the settings were closed without Save.
        if key.trim().is_empty()
            && let Some(platform) = service.and_then(Platform::of_service)
            && self.preferences.accounts.contains_key(&platform)
        {
            self.use_account(platform, Some(destination))?;
            return self.start_stream(destination);
        }
        self.engine
            .start_stream(destination, &self.settings, &key)
            .map_err(text)
    }

    /// `libobs` tries for more than an hour, while the app looks as if it was live.
    fn end_lost_streams(&mut self) {
        let is_over = |lost: &Instant| lost.elapsed() > LONGEST_LOSS;
        let over: Vec<_> = self.lost.extract_if(.., |_, lost| is_over(lost)).collect();
        for (id, _) in over {
            self.engine.end(
                OutputId::Stream(id),
                "The connection was lost and did not come back. Check your internet, then press Go \
                 Live."
                    .into(),
            );
        }
    }

    fn stop_stream(&mut self, destination: u64) {
        self.accounts.stop_preparing(Some(destination));
        self.stream_stopped(destination);
        self.engine.stop(OutputId::Stream(destination));
    }

    fn start_recording(&mut self) -> Outcome {
        self.start_layouts(OutputId::Recording, Self::record)
    }

    /// Starts something for each layout in use, except where it already runs. A
    /// problem with one does not stop the other (ORI-11).
    fn start_layouts(
        &mut self,
        id: fn(Layout) -> OutputId,
        start: fn(&mut Self, Layout) -> Outcome,
    ) -> Outcome {
        let mut problems = Vec::new();
        for layout in self.settings.layouts() {
            if !self.is_running(|other| other == id(layout)) {
                problems.extend(start(self, layout).err());
            }
        }
        // Both often have the same one.
        problems.dedup();
        if problems.is_empty() {
            Ok(())
        } else {
            Err(problems.join("\n"))
        }
    }

    /// Records both layouts into the settings folder, for tests.
    pub fn record_both(&mut self) -> Outcome {
        self.settings.recording_folder = Some(self.folder.join("recordings"));
        Layout::ALL
            .into_iter()
            .try_for_each(|layout| self.record(layout))
    }

    fn record(&mut self, layout: Layout) -> Outcome {
        self.require_no_test()?;
        let folder = self.recording_folder();
        let started = self.engine.start_recording(layout, &self.settings, &folder);
        started.map(|_| ()).map_err(text)
    }

    fn start_camera(&mut self, layout: Layout) -> Outcome {
        self.require_no_test()?;
        let started = self.engine.start_camera(layout, &self.settings);
        started.map_err(text)
    }

    fn start_replay(&mut self) -> Outcome {
        self.require_no_test()?;
        if self.settings.replay_seconds == 0 {
            return Err("Choose a replay length in Settings first.".into());
        }
        self.start_layouts(OutputId::Replay, |app, layout| {
            let folder = app.recording_folder();
            let seconds = app.settings.replay_seconds;
            let started = app
                .engine
                .start_replay(layout, &app.settings, &folder, seconds);
            started.map_err(text)
        })
    }

    fn save_replay(&mut self) -> Outcome {
        let mut saved = false;
        for layout in Layout::ALL {
            saved |= self.engine.save_replay(layout);
        }
        if !saved {
            return Err("Start the replay first.".into());
        }
        self.tell("Replay saved.", false);
        Ok(())
    }

    /// Saves a picture of each layout in use, or of one source.
    fn take_pictures(&mut self, source: Option<&str>) -> Outcome {
        let pictures: Vec<_> = if let Some(name) = source {
            let mut sources = self.model.sources().iter();
            let source = sources
                .find(|(_, source)| source.name == name)
                .and_then(|(&id, _)| self.engine.source(id))
                .ok_or("This source has no picture.")?;
            // Not every sign can be in a file name.
            let name = name.replace(|sign: char| !sign.is_alphanumeric() && sign != '-', " ");
            vec![(name, source.picture())]
        } else {
            let layouts = self.settings.layouts();
            let picture = |layout| {
                let name = match layout {
                    Layout::Horizontal => "Horizontal",
                    Layout::Vertical => "Vertical",
                };
                (name.into(), self.engine.canvas(layout).picture())
            };
            layouts.map(picture).collect()
        };
        let folder = self.recording_folder();
        for (name, picture) in pictures {
            let format = "TwinFrame %CCYY-%MM-%DD %hh-%mm-%ss";
            let dated = self.core().dated_file_name(format, "png");
            let file = folder.join(dated.replace(".png", &format!(" {name}.png")));
            self.pictures.push(thread::spawn(move || {
                let picture = picture.wait().ok_or("There was nothing to see.")?;
                let is_saved = file
                    .parent()
                    .is_some_and(|folder| fs::create_dir_all(folder).is_ok())
                    && save_picture(&file, &picture);
                is_saved
                    .then(|| file.clone())
                    .ok_or_else(|| format!("{} could not be written.", file.display()))
            }));
        }
        Ok(())
    }

    fn keep_pictures(&mut self) {
        let is_done = |thread: &mut JoinHandle<_>| thread.is_finished();
        let done: Vec<_> = self.pictures.extract_if(.., is_done).collect();
        for thread in done {
            self.state_changed = true;
            match thread.join() {
                Ok(Ok(file)) => {
                    self.tell(format!("Screenshot saved: {}", file.display()), false);
                    self.last_picture = file;
                }
                Ok(Err(problem)) => self.tell(format!("No screenshot. {problem}"), true),
                Err(_) => self.tell("The screenshot failed.", true),
            }
        }
    }

    pub fn recording_folder(&self) -> PathBuf {
        self.settings
            .recording_folder
            .clone()
            .unwrap_or_else(default_video_folder)
    }

    // Settings and files.

    pub fn save_settings(&mut self, mut settings: Settings, keys: &[(u64, String)]) -> Outcome {
        for destination in &mut settings.destinations {
            destination.name = destination.name.trim().into();
            destination.custom_server = destination.custom_server.trim().into();
        }
        settings.validate().map_err(text)?;
        let removed: Vec<_> = self
            .settings
            .streams()
            .map(|old| old.id)
            .filter(|&old| settings.stream(old).is_none())
            .collect();
        self.forget_moved_streams(&settings);
        for destination in removed {
            keys::save(destination, "")?;
            // Nothing on the screen would belong to its stream any more.
            self.stop_stream(destination);
        }
        // The key of one platform must not go to another one.
        for old in &self.settings.destinations {
            let mut new = settings.destinations.iter();
            if new.any(|new| new.id == old.id && new.service != old.service) {
                keys::save(old.id, "")?;
            }
        }
        for (id, key) in keys {
            if settings.destinations.iter().any(|d| d.id == *id) {
                keys::save(*id, key.trim())?;
            }
        }
        self.settings = settings;
        self.state.forget_keys();
        let path = self.profile_file()?;
        self.saver.save(path, File::Settings(self.settings.clone()));
        self.engine.configure(&self.settings).map_err(text)
    }

    pub fn save_preferences(&self) {
        let path = self.folder.join(PREFERENCES);
        self.saver
            .save(path, File::Preferences(Box::new(self.preferences.clone())));
    }

    fn profile_file(&self) -> Result<PathBuf, String> {
        file(&self.folder, PROFILES, &self.preferences.profile)
    }

    pub fn is_save_due(&self) -> bool {
        self.unsaved_since
            .is_some_and(|since| since.elapsed() > SAVE_DELAY)
    }

    /// Keeps what plugins want to save with the scenes.
    pub fn set_plugin_data(&mut self, data: Map<String, Value>) {
        if self.model.plugin_data != data {
            self.model.plugin_data = data;
            self.unsaved_since.get_or_insert_with(Instant::now);
        }
    }

    /// Keeps the settings that sources tell only when asked. This is not a step
    /// to undo, because the user did not change anything here.
    pub fn complete_settings(&mut self) {
        // What plugins changed before is one.
        self.keep_outside_settings();
        self.engine.complete_settings();
        let mut changed = self.model.clone();
        for change in self.engine.take_outside_settings() {
            let _ = match change.filter {
                Some(filter) => changed.set_filter_settings(change.source, filter, change.settings),
                None => changed.set_source_settings(change.source, change.settings),
            };
        }
        if self.model != changed {
            self.model = changed;
            self.unsaved_since.get_or_insert_with(Instant::now);
        }
    }

    pub fn save_model(&mut self) {
        if self.unsaved_since.take().is_some()
            && let Ok(path) = file(&self.folder, COLLECTIONS, &self.preferences.collection)
        {
            self.saver.save(path, File::Collection(self.model.clone()));
        }
    }

    /// Writes the open scene collection and profile, also if nobody changed them
    /// yet: they would vanish from the lists when another one opens.
    fn write_open_files(&mut self) -> Outcome {
        self.save_model();
        let collection = file(&self.folder, COLLECTIONS, &self.preferences.collection)?;
        let profile = file(&self.folder, PROFILES, &self.preferences.profile)?;
        self.saver.flush();
        if !collection.exists() {
            let model = self.model.clone();
            self.saver.save(collection, File::Collection(model));
        }
        if !profile.exists() {
            let settings = self.settings.clone();
            self.saver.save(profile, File::Settings(settings));
        }
        self.saver.flush();
        Ok(())
    }

    /// Opens a scene collection, or creates it (SRC-01).
    fn open_collection(&mut self, name: String) -> Outcome {
        let name = self.known_name(COLLECTIONS, &name).unwrap_or(name);
        let path = file(&self.folder, COLLECTIONS, &name)?;
        self.write_open_files()?;
        let model: Collection = load_and_back_up(&path).map_err(text)?;
        self.preferences.collection = name;
        self.save_preferences();
        // The numbers of the sources mean something else there.
        self.copied_item = self.copied_item.take().and_then(CopiedItem::without_origin);
        self.replace_model(model);
        self.tell_lacking_files();
        Ok(())
    }

    /// Gives the open scene collection or profile another name.
    fn rename_file(&mut self, kind: &str, name: String) -> Outcome {
        let old = self.open_name(kind).clone();
        let (from, to) = (
            file(&self.folder, kind, &old)?,
            file(&self.folder, kind, &name)?,
        );
        if let Some(other) = self.known_name(kind, &name)
            && other != old
        {
            return Err(format!("There is already one with the name \"{other}\"."));
        }
        self.write_open_files()?;
        fs::rename(&from, &to).map_err(text)?;
        // There may be none.
        let _ = fs::rename(backup(&from), backup(&to));
        *self.open_name(kind) = name;
        self.save_preferences();
        Ok(())
    }

    /// Deletes a scene collection or profile. Another one opens if it was open.
    fn delete_file(&mut self, kind: &str, name: &str) -> Outcome {
        let path = file(&self.folder, kind, name)?;
        let names = self.names(kind);
        let mut others = names.iter().filter(|other| *other != name);
        let (true, Some(other)) = (names.iter().any(|known| known == name), others.next()) else {
            return Err("This cannot be deleted, because there is no other one.".into());
        };
        if self.open_name(kind) == name {
            if kind == PROFILES {
                self.open_profile(other.clone())?;
            } else {
                self.open_collection(other.clone())?;
            }
        }
        self.saver.flush();
        if kind == PROFILES {
            // A damaged one can be deleted too.
            let settings: Settings = load(&path).unwrap_or_default();
            for destination in &settings.destinations {
                keys::save(destination.id, "")?;
            }
            // There may be nothing.
            let _ = fs::remove_dir_all(self.folder.join(PLUGIN_SETTINGS).join(kind).join(name));
        }
        // There may be none.
        let _ = fs::remove_file(backup(&path));
        fs::remove_file(path).map_err(text)
    }

    /// The name of the open scene collection or profile.
    fn open_name(&mut self, kind: &str) -> &mut String {
        if kind == PROFILES {
            &mut self.preferences.profile
        } else {
            &mut self.preferences.collection
        }
    }

    fn export_collection(&mut self, path: &Path) -> Outcome {
        save(path, &self.model).map_err(text)?;
        let text = format!("Scenes exported to {}.", path.display());
        self.tell(text, false);
        Ok(())
    }

    /// Adds the scene collection from a file of this app under a free name.
    fn import_exported(&mut self, path: &Path, model: Collection) -> Outcome {
        let wanted = path.file_stem().unwrap_or_default().to_string_lossy();
        let name = self.free_name(COLLECTIONS, &wanted);
        // Checks the name before anything changes.
        file(&self.folder, COLLECTIONS, &name)?;
        self.write_open_files()?;
        self.preferences.collection.clone_from(&name);
        self.save_preferences();
        self.replace_model(model);
        self.tell(format!("Imported \"{name}\" with both layouts."), false);
        self.tell_lacking_files();
        Ok(())
    }

    /// Adds a scene collection of OBS Studio under a free name.
    fn import_collection(&mut self, path: &Path) -> Outcome {
        match load::<Collection>(path) {
            Ok(model) => return self.import_exported(path, model),
            Err(error @ StoreError::TooNew(_)) => return Err(text(error)),
            Err(_) => {}
        }
        let json = fs::read_to_string(path).map_err(|_| "The file could not be read.")?;
        let import = import_obs(&json).map_err(text)?;
        let wanted = path.file_stem().unwrap_or_default().to_string_lossy();
        let name = self.free_name(COLLECTIONS, &format!("{wanted} (from OBS)"));
        // Checks the name before anything changes.
        file(&self.folder, COLLECTIONS, &name)?;
        self.write_open_files()?;
        self.preferences.collection.clone_from(&name);
        self.save_preferences();
        self.replace_model(import.collection);
        self.unplaced = import.unplaced;
        self.place_imported();

        let missing = self
            .model
            .sources()
            .iter()
            .filter(|(id, source)| source.scene.is_none() && self.engine.source(**id).is_none())
            .map(|(_, source)| source.name.clone());
        let missing: Vec<_> = missing.collect();
        let mut message = format!("Imported \"{name}\" into the horizontal layout.");
        if !missing.is_empty() {
            message += "\nNot shown, because the plugin is missing: ";
            message += &missing.join(", ");
        }
        if let Some(lacking) = self.lacking_files_text() {
            message = format!("{message}\n{lacking}");
        }
        let is_problem = !missing.is_empty() || !self.lacking_files.is_empty();
        self.tell(message, is_problem);
        Ok(())
    }

    /// Places imported items as soon as the size of their source is known. Items
    /// that the user has moved meanwhile stay where they are.
    fn place_imported(&mut self) {
        let mut placed = false;
        let (engine, model) = (&self.engine, &mut self.model);
        self.unplaced.retain(|item| {
            let still_waits = model
                .item(item.scene, item.item)
                .is_ok_and(|(layout, found)| found.rect == Rect::full(layout));
            if !still_waits {
                return false;
            }
            let size = engine.source(item.source).map(obs::Source::size);
            let Some(rect) = size.and_then(|size| item.rect(size)) else {
                return true;
            };
            placed |= model.place_locked(item.scene, item.item, rect).is_ok();
            false
        });
        if placed {
            self.model_changed();
        }
    }

    /// Looks for the files of all sources and their filters.
    fn find_lacking_files(&mut self) {
        let lacks = |id: SourceId, source: &twinframe_core::Source| {
            let filters = source.filters.iter();
            let filters = filters.filter_map(|filter| self.engine.filter(id, filter.id));
            let mut all = self.engine.source(id).into_iter().chain(filters);
            all.any(obs::Source::lacks_file)
        };
        let sources = self.model.sources().iter();
        let lacking = sources.filter(|(id, source)| lacks(**id, source));
        self.lacking_files = lacking.map(|(&id, _)| id).collect();
    }

    fn lacking_files_text(&mut self) -> Option<String> {
        self.find_lacking_files();
        let sources = self.model.sources();
        let names: Vec<_> = self
            .lacking_files
            .iter()
            .map(|id| &sources[id].name[..])
            .collect();
        (!names.is_empty()).then(|| {
            format!(
                "A file was moved or deleted. Choose it again in the settings of: {}",
                names.join(", ")
            )
        })
    }

    fn tell_lacking_files(&mut self) {
        if let Some(text) = self.lacking_files_text() {
            self.tell(text, true);
        }
    }

    fn replace_model(&mut self, model: Collection) {
        self.deselect();
        self.drag = None;
        self.unplaced.clear();
        self.unfilled.clear();
        self.history = History::default();
        self.last_edit = None;
        // IDs repeat between collections, so nothing may be taken over.
        self.engine.clear();
        self.model = model;
        if self.studio.is_some() {
            self.put_on_air(self.model.current().clone());
        }
        self.model_changed();
    }

    /// Opens a profile, or creates it with the current settings (UX-03).
    fn open_profile(&mut self, name: String) -> Outcome {
        let name = self.known_name(PROFILES, &name).unwrap_or(name);
        if self.is_running(|_| true) {
            return Err(STILL_RUNNING.into());
        }
        self.accounts.stop_preparing(None);
        let path = file(&self.folder, PROFILES, &name)?;
        self.write_open_files()?;
        if path.exists() {
            self.settings = load_and_back_up(&path).map_err(text)?;
        } else {
            // Each destination needs its own stream key.
            self.settings.destinations.clear();
            self.saver.save(path, File::Settings(self.settings.clone()));
        }
        self.preferences.profile = name;
        self.save_preferences();
        self.state.forget_keys();
        self.engine.configure(&self.settings).map_err(text)
    }

    /// Adds a profile of OBS Studio under a free name and opens it. The stream
    /// key goes to the password store.
    fn import_profile(&mut self, path: &Path) -> Outcome {
        if self.is_running(|_| true) {
            return Err(STILL_RUNNING.into());
        }
        let beside = |name| fs::read_to_string(path.with_file_name(name)).ok();
        let ini = fs::read_to_string(path).map_err(|_| "The file could not be read.")?;
        let id = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(1, |time| time.as_millis() as u64);
        let service = beside("service.json");
        let encoder = beside("streamEncoder.json");
        let mut import = import_obs_profile(&ini, service.as_deref(), encoder.as_deref(), id);
        import.settings.validate().map_err(text)?;
        if import
            .settings
            .recording_folder
            .take_if(|folder| !folder.is_dir())
            .is_some()
        {
            let note = "Recordings go to your video folder, because the folder of OBS is missing.";
            import.notes.push(note.into());
        }
        if import.name.is_empty() {
            let folder = path.parent().and_then(Path::file_name).unwrap_or_default();
            import.name = folder.to_string_lossy().into();
        }
        let name = self.free_name(PROFILES, &format!("{} (from OBS)", import.name));
        let file = file(&self.folder, PROFILES, &name)?;
        if !import.key.is_empty()
            && let Err(error) = keys::save(id, &import.key)
        {
            import.notes.push(format!("{error} Enter it in Settings."));
        }

        self.write_open_files()?;
        self.settings = import.settings;
        self.saver.save(file, File::Settings(self.settings.clone()));
        self.preferences.profile.clone_from(&name);
        self.save_preferences();
        self.state.forget_keys();
        let mut message = format!("Imported the profile \"{name}\".");
        for note in &import.notes {
            message += "\n";
            message += note;
        }
        self.tell(message, !import.notes.is_empty());
        self.engine.configure(&self.settings).map_err(text)
    }

    /// A free name for something that is imported.
    fn free_name(&self, kind: &str, wanted: &str) -> String {
        (1..)
            .map(|number| match number {
                1 => wanted.to_owned(),
                _ => format!("{wanted} {number}"),
            })
            .find(|name| self.known_name(kind, name).is_none())
            .expect("there are more numbers than names")
    }

    /// The scene collection or profile with this name. Some systems see no
    /// difference between small and capital letters.
    fn known_name(&self, kind: &str, name: &str) -> Option<String> {
        let names = self.names(kind);
        let exact = names.iter().find(|known| *known == name);
        let is_same = |known: &&String| known.to_lowercase() == name.to_lowercase();
        exact.or_else(|| names.iter().find(is_same)).cloned()
    }

    pub fn log_folder(&self) -> PathBuf {
        self.folder.join("logs")
    }

    pub fn names(&self, kind: &str) -> Vec<String> {
        let mut names = twinframe_core::file_names(&self.folder.join(kind));
        let current = if kind == PROFILES {
            &self.preferences.profile
        } else {
            &self.preferences.collection
        };
        if !names.contains(current) {
            names.push(current.clone());
            names.sort();
        }
        names
    }

    // Time.

    /// Runs about 30 times a second.
    pub fn tick(&mut self) {
        self.state_changed |= self.run_hotkeys();
        if let Some(test) = &mut self.hardware_test {
            self.state_changed |= test.tick(&mut self.engine);
        }
        if let Some(test) = &mut self.benchmark {
            test.tick(&mut self.engine);
        }
        let was_running = self.engine.any_running();
        let changed = self.engine.poll();
        self.state_changed |= !changed.is_empty();
        // A stream that never had a connection can leave later than it stopped.
        let stopped = was_running && !self.engine.any_running()
            || changed
                .iter()
                .any(|status| matches!(status.state, OutputState::Stopped(_)));
        for status in changed {
            let name = self.output_name(status.id);
            if let (OutputId::Stream(id), OutputState::Stopped(None)) = (status.id, &status.state) {
                self.stream_ended(id);
            }
            if let OutputId::Stream(id) = status.id {
                match status.state {
                    OutputState::Running => {
                        if self.lost.remove(&id).is_some() {
                            self.tell(format!("{name}: connected again."), false);
                        }
                        self.stream_runs(id);
                    }
                    // It comes again for each try.
                    OutputState::Reconnecting if !self.lost.contains_key(&id) => {
                        self.lost.insert(id, Instant::now());
                        self.tell(
                            format!(
                                "{name}: the connection was lost. The app tries to connect again \
                                 for up to 5 minutes."
                            ),
                            false,
                        );
                    }
                    OutputState::Stopped(_) => {
                        self.lost.remove(&id);
                        self.stream_stopped(id);
                    }
                    _ => {}
                }
            }
            match status.state {
                OutputState::Stopped(Some(problem)) => {
                    self.tell(format!("{name} stopped. {problem}"), true);
                }
                OutputState::Stopped(None) if matches!(status.id, OutputId::Recording(_)) => {
                    let folder = self.recording_folder();
                    let is_full = self.disk.is_full();
                    let reason = if is_full {
                        " It ended because the disk is full. Delete files, or choose another folder \
                         in Settings."
                    } else {
                        ""
                    };
                    let text = format!("Recording saved in {}.{reason}", folder.display());
                    self.tell(text, is_full);
                }
                _ => {}
            }
        }
        self.end_lost_streams();
        // Settings that were changed meanwhile apply now.
        if stopped
            && self.require_no_test().is_ok()
            && let Err(error) = self.engine.configure(&self.settings)
        {
            self.tell(error.to_string(), true);
        }
        if self.is_save_due() {
            self.save_model();
        }
        self.keep_pictures();
        self.look_at_streams();
        self.state_changed |= self.keep_answers();
        self.state_changed |= self.state.keep_keys();
        self.watch_computer();
        if let Some(error) = self.saver.error() {
            self.is_unwritten = true;
            self.tell(error.to_string(), true);
        }
        if !self.unplaced.is_empty() {
            self.place_imported();
        }
        if !self.unfilled.is_empty() {
            self.fill_new();
        }
        self.keep_outside_changes();
        if self.settings_checked.elapsed() >= SETTINGS_CHECK {
            self.settings_checked = Instant::now();
            self.keep_outside_settings();
        }
        self.update_outlines();
    }

    /// Keeps the computer awake while something runs, and stops recordings before
    /// the disk is full.
    fn watch_computer(&mut self) {
        let is_running = self.engine.any_running();
        if let Some(keep_awake) = &mut self.keep_awake {
            keep_awake.set(is_running);
        }
        let is_recording = |id| matches!(id, OutputId::Recording(_));
        let folder = self
            .is_running(is_recording)
            .then(|| self.recording_folder());
        match self.disk.tick(folder) {
            Some(Shortage::Low) => {
                let free = self.disk.free.unwrap_or(0) as f64 / f64::from(1 << 30);
                self.tell(
                    format!(
                        "Only {free:.1} GB are free on the disk with your recordings. Recording \
                         stops when it is full."
                    ),
                    true,
                );
            }
            // The user hears of it once the file is complete.
            Some(Shortage::Full) => self.stop_all(is_recording),
            None => return,
        }
        self.state_changed = true;
    }

    /// Takes over what a remote control changed directly in `libobs` (UX-08).
    fn keep_outside_changes(&mut self) {
        let changes = self.engine.take_outside_changes();
        if changes.is_empty() {
            return;
        }
        // Sliders and moving sources change many times a second.
        let is_gradual = |change: &OutsideChange| {
            matches!(
                change,
                OutsideChange::Volume(..) | OutsideChange::Placed(..) | OutsideChange::Offset(..)
            )
        };
        let key = changes.iter().all(is_gradual).then(|| "outside".into());
        // One edit, so that `libobs` never gets the older value of another change.
        let result = self.edit(key, |model| {
            for &change in &changes {
                match change {
                    OutsideChange::Visible(scene, item, on) => model.set_visible(scene, item, on),
                    OutsideChange::Muted(source, on) => model.set_muted(source, on),
                    OutsideChange::Volume(source, volume) => {
                        model.set_volume(source, volume.clamp(0.0, 1.0))
                    }
                    OutsideChange::Placed(scene, item, place) => {
                        model.set_place_locked(scene, item, &place)
                    }
                    OutsideChange::Offset(source, ms) => {
                        model.set_sync_offset(source, ms.clamp(-950, 20_000))
                    }
                    OutsideChange::FilterEnabled(source, filter, on) => {
                        model.set_filter_enabled(source, filter, on)
                    }
                }?;
            }
            Ok(())
        });
        if let Err(problem) = result {
            log::error(&problem);
        }
        // Undoes a volume above the limit of this app.
        self.engine.apply(&self.model);
        self.state_changed = true;
    }

    /// Takes over sources, scenes and filters that a plugin added or removed.
    fn adopt_outside_objects(&mut self) {
        let mut adopted = self.model.clone();
        if !self.engine.adopt(&mut adopted) {
            return;
        }
        let result = self.edit(None, |model| {
            *model = adopted;
            Ok(())
        });
        if let Err(problem) = result {
            log::error(&problem);
        }
        // Also when only `libobs` has to change, such as for the last scene.
        self.apply();
        self.state_changed = true;
    }

    fn keep_outside_settings(&mut self) {
        self.adopt_outside_objects();
        let changes = self.engine.take_outside_settings();
        if changes.is_empty() {
            return;
        }
        let result = self.edit(Some("outside settings".into()), |model| {
            for change in changes {
                match change.filter {
                    Some(filter) => {
                        model.set_filter_settings(change.source, filter, change.settings)
                    }
                    None => model.set_source_settings(change.source, change.settings),
                }?;
            }
            Ok(())
        });
        if let Err(problem) = result {
            log::error(&problem);
        }
        if let Some(form) = &self.form {
            self.open_form(form.target);
        }
        self.state_changed = true;
    }

    pub fn is_recording_paused(&self) -> bool {
        let mut outputs = self.engine.output_status();
        outputs.any(|status| status.state == OutputState::Paused)
    }

    pub fn output_name(&self, id: OutputId) -> String {
        let layout_name = |layout| match layout {
            Layout::Horizontal => "horizontal",
            Layout::Vertical => "vertical",
        };
        match id {
            OutputId::Recording(layout) => format!("Recording ({})", layout_name(layout)),
            OutputId::Replay(layout) => format!("Replay ({})", layout_name(layout)),
            OutputId::Camera(layout) => format!("Virtual camera ({})", layout_name(layout)),
            OutputId::Test(layout) => format!("Test ({})", layout_name(layout)),
            OutputId::Stream(id) => {
                let mut channels = self.settings.destinations.iter();
                match self.settings.stream(id) {
                    // Two streams have this name.
                    Some(stream) if channels.all(|d| d.id != id || d.second_id.is_some()) => {
                        format!("{} ({})", stream.name, layout_name(stream.layout))
                    }
                    Some(stream) => stream.name,
                    None => "Stream".into(),
                }
            }
        }
    }

    /// Ends every output and waits, so that recordings are complete.
    pub fn finish(&mut self) {
        self.finish_accounts();
        if self.is_unwritten {
            // The disk can have space again.
            self.unsaved_since.get_or_insert_with(Instant::now);
            self.save_preferences();
            if let Ok(path) = self.profile_file() {
                self.saver.save(path, File::Settings(self.settings.clone()));
            }
        }
        self.save_model();
        // They use `libobs`.
        for picture in self.pictures.drain(..) {
            let _ = picture.join();
        }
        self.stop_all(|_| true);
        if self.settings.delay_seconds > 0 {
            // Does not wait for the delay.
            self.stop_all(|id| matches!(id, OutputId::Stream(_)));
        }
        let start = Instant::now();
        while self.engine.any_running() && start.elapsed() < Duration::from_secs(10) {
            self.engine.poll();
            thread::sleep(Duration::from_millis(10));
        }
    }
}

const PREFERENCES: &str = "preferences.json";
pub const COLLECTIONS: &str = "collections";
pub const PROFILES: &str = "profiles";
/// What plugins keep, with a folder for each profile. The bridge makes them.
pub const PLUGIN_SETTINGS: &str = "plugin-settings";

/// What was on disk when the app started.
#[derive(Default)]
pub struct Saved {
    pub model: Collection,
    pub settings: Settings,
    pub preferences: Preferences,
    pub problem: Option<String>,
}

impl Saved {
    /// Damaged files are kept under another name, so that nothing is lost.
    pub fn load(folder: &Path) -> Self {
        let mut problems = Vec::new();
        let preferences: Preferences = load_or_keep(&folder.join(PREFERENCES), &mut problems);
        let model = match file(folder, COLLECTIONS, &preferences.collection) {
            Ok(path) => load_or_keep(&path, &mut problems),
            Err(_) => Collection::default(),
        };
        let settings = match file(folder, PROFILES, &preferences.profile) {
            Ok(path) => load_or_keep(&path, &mut problems),
            Err(_) => Settings::default(),
        };
        Self {
            model,
            settings,
            preferences,
            problem: (!problems.is_empty()).then(|| problems.join("\n")),
        }
    }
}

fn load_or_keep<T: Stored>(path: &Path, problems: &mut Vec<String>) -> T {
    load_and_back_up(path).unwrap_or_else(|error: StoreError| {
        let time = SystemTime::now().duration_since(UNIX_EPOCH);
        let kept = path.with_extension(format!("{}.old", time.unwrap_or_default().as_secs()));
        let moved = fs::rename(path, &kept).is_ok();
        let copy = load_backup(path);
        problems.push(if moved {
            let instead = if copy.is_some() {
                "uses the copy from its last start"
            } else {
                "starts without it"
            };
            let kept = kept.display();
            format!("{error} It was kept as {kept}, and the app {instead}.")
        } else {
            error.to_string()
        });
        copy.unwrap_or_default()
    })
}

fn file(folder: &Path, kind: &str, name: &str) -> Result<PathBuf, String> {
    named_file(&folder.join(kind), name)
        .ok_or_else(|| "Use a name without / \\ : * ? \" < > | characters.".into())
}

/// Where OBS Studio keeps its scene collections or profiles, if it was used here.
pub fn obs_folder(kind: &str) -> Option<PathBuf> {
    let folder = config_folder()?.join("obs-studio/basic").join(kind);
    folder.is_dir().then_some(folder)
}

/// Where apps keep the settings of this user.
pub fn config_folder() -> Option<PathBuf> {
    let variable = |name| env::var_os(name).filter(|value| !value.is_empty());
    let variable = |name| variable(name).map(PathBuf::from);
    if cfg!(windows) {
        variable("APPDATA")
    } else if cfg!(target_os = "macos") {
        Some(variable("HOME")?.join("Library/Application Support"))
    } else {
        variable("XDG_CONFIG_HOME").or_else(|| Some(variable("HOME")?.join(".config")))
    }
}

fn default_video_folder() -> PathBuf {
    let home = env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" });
    let videos = if cfg!(target_os = "macos") {
        "Movies"
    } else {
        "Videos"
    };
    PathBuf::from(home.unwrap_or_default()).join(videos)
}

pub fn text(error: impl ToString) -> String {
    error.to_string()
}

/// The current settings of a source for its form, with the plugin's defaults.
pub fn form_values(source: &obs::Source) -> Value {
    serde_json::from_str(&source.settings().to_json_with_defaults()).unwrap_or_else(|_| json!({}))
}
