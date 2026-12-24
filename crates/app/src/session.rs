use std::{
    cell::{Cell, RefCell},
    collections::VecDeque,
    time::{Duration, Instant},
};

use twinframe_core::{Layout, Look, Point, WebPage};
use twinframe_engine::OutputId;

use crate::{
    app::{App, COLLECTIONS, Mouse, PROFILES},
    bridge::{Frontend, Handlers, Window},
    command::Command,
    log,
};

/// Connects the app to its window.
///
/// Updating the window can make a plugin or the interface send a new command
/// before the update returns. So the app is never borrowed during an update, and
/// commands wait in a queue while another one runs.
pub struct Session<'w> {
    app: RefCell<App>,
    queue: RefCell<VecDeque<Command>>,
    frontend: RefCell<Option<Frontend>>,
    look: Cell<Option<Look>>,
    compact: Cell<bool>,
    pages: RefCell<Vec<WebPage>>,
    /// The scene collection whose data the plugins have.
    collection: RefCell<String>,
    statistics_due: Cell<Instant>,
    window: &'w Window<'w>,
}

impl<'w> Session<'w> {
    pub fn new(app: App, window: &'w Window<'w>) -> Self {
        Self {
            // The window has these already.
            pages: RefCell::new(app.preferences.pages.clone()),
            collection: RefCell::new(app.preferences.collection.clone()),
            app: RefCell::new(app),
            queue: RefCell::default(),
            frontend: RefCell::default(),
            look: Cell::default(),
            compact: Cell::default(),
            statistics_due: Cell::new(Instant::now()),
            window,
        }
    }

    /// Runs waiting commands, then shows the result.
    fn run_queue(&self) {
        let Ok(mut app) = self.app.try_borrow_mut() else {
            return;
        };
        let next = || self.queue.borrow_mut().pop_front();
        while let Some(command) = next() {
            if matches!(
                command,
                Command::SavePlugins
                    | Command::OpenCollection { .. }
                    | Command::ImportCollection { .. }
            ) {
                self.ask_plugins(&mut app);
            }
            app.handle(command);
            if let Some(source) = app.interacting.take()
                && let Some(source) = app.engine.source(source)
            {
                self.window.interact(source);
            }
            if *self.collection.borrow() != app.preferences.collection {
                self.collection
                    .borrow_mut()
                    .clone_from(&app.preferences.collection);
                self.window.load_plugin_data(&app.model.plugin_data);
                // For sources of a kind that a script has just added.
                app.apply();
                // The plugins need the new scenes before the next command.
                break;
            }
        }
        drop(app);
        self.publish();
        if !self.queue.borrow().is_empty() {
            self.run_queue();
        }
    }

    /// Plugins do not say when their data changes, so this asks them.
    fn ask_plugins(&self, app: &mut App) {
        app.complete_settings();
        if let Some(data) = self.window.save_plugin_data(&app.model.plugin_data) {
            app.set_plugin_data(data);
        }
    }

    /// Shows the current state in the window and tells plugins.
    pub fn publish(&self) {
        let Ok(mut app) = self.app.try_borrow_mut() else {
            return;
        };
        let changes = app.changes();
        let frontend = frontend(&app);
        let look = app.preferences.look.checked();
        let compact = app.preferences.compact;
        let pages = app.preferences.pages.clone();
        drop(app);
        if self.look.replace(Some(look)) != Some(look) {
            self.window.set_look(look);
        }
        if self.compact.replace(compact) != compact {
            self.window.set_compact(compact);
        }
        // Closing a page takes a moment, in which other events come in.
        if self.pages.replace(pages.clone()) != pages {
            self.window.set_pages(&pages);
        }
        if let Some(changes) = changes {
            self.window.update(&changes);
        }
        let is_new = self.frontend.replace(Some(frontend.clone())).as_ref() != Some(&frontend);
        if is_new {
            // SAFETY: the engine keeps the scenes and outputs. A command that
            // removes one can only run after the window took its references.
            unsafe { self.window.update_frontend(&frontend) }
        }
    }

    /// Completes recordings and saves everything.
    pub fn finish(&self) {
        self.app.borrow_mut().finish();
    }
}

fn frontend(app: &App) -> Frontend {
    let scenes: Vec<_> = app
        .model
        .scenes()
        .iter()
        .filter_map(|scene| Some((scene.id, app.engine.scene(scene.id, Layout::Horizontal)?)))
        .collect();
    let index = |id| scenes.iter().position(|(scene, _)| *scene == id);
    let edited = app.model.current().id;
    let transition = app.model.transition_to(app.model.current());
    Frontend {
        transition: transition.kind.clone(),
        transition_ms: transition.duration_ms,
        current_scene: index(app.on_air()).unwrap_or(0),
        preview_scene: app.studio.as_ref().map(|_| index(edited).unwrap_or(0)),
        scenes: scenes.iter().map(|(_, scene)| scene.source()).collect(),
        streaming: app.engine.output(|id| matches!(id, OutputId::Stream(_))),
        recording: app.engine.output(|id| matches!(id, OutputId::Recording(_))),
        recording_paused: app.is_recording_paused(),
        previews_paused: app.preferences.previews_paused,
        has_replay: app.settings.replay_seconds > 0,
        has_camera: app.engine.has_camera(),
        replay: app.engine.output(|id| matches!(id, OutputId::Replay(_))),
        camera: app.engine.output(|id| matches!(id, OutputId::Camera(_))),
        screenshot: app.last_picture.display().to_string(),
        canvases: Layout::ALL.map(|layout| app.engine.canvas(layout).as_ptr()),
        recording_folder: app.recording_folder().display().to_string(),
        collections: app.names(COLLECTIONS),
        collection: app.preferences.collection.clone(),
        profiles: app.names(PROFILES),
        profile: app.preferences.profile.clone(),
    }
}

impl Handlers for Session<'_> {
    fn closing(&self) {
        if let Ok(mut app) = self.app.try_borrow_mut() {
            self.ask_plugins(&mut app);
        }
    }

    fn command(&self, json: &str) {
        match serde_json::from_str(json) {
            Ok(command) => self.queue.borrow_mut().push_back(command),
            // The error can quote the command, which can hold a stream key.
            Err(_) => {
                log::error("the interface sent an unknown command");
                return;
            }
        }
        self.run_queue();
    }

    fn tick(&self) {
        let Ok(mut app) = self.app.try_borrow_mut() else {
            return;
        };
        let message = app.message.as_ref().map(|message| message.id);
        if app.is_save_due() {
            self.ask_plugins(&mut app);
        }
        app.tick();
        let now = Instant::now();
        let is_due = now >= self.statistics_due.get();
        if is_due {
            self.statistics_due.set(now + Duration::from_secs(1));
            app.watch_frames();
        }
        let changed = std::mem::take(&mut app.state_changed)
            || app.message.as_ref().map(|message| message.id) != message;
        let levels = app.levels();
        let statistics = is_due.then(|| app.statistics()).flatten();
        drop(app);

        self.window.update_levels(&levels);
        if let Some(statistics) = statistics {
            self.window.update(&statistics);
        }
        if changed {
            self.publish();
        }
    }

    fn preview_resized(&self, layout: Layout, width: u32, height: u32) {
        if let Ok(mut app) = self.app.try_borrow_mut() {
            app.preview_resized(layout, width, height);
        }
    }

    fn preview_shown(&self, layout: Layout, shown: bool) {
        if let Ok(app) = self.app.try_borrow() {
            app.preview_shown(layout, shown);
        }
    }

    fn preview_mouse(&self, layout: Layout, mouse: Mouse, position: Point, snap: bool) {
        if let Ok(mut app) = self.app.try_borrow_mut() {
            app.mouse(layout, mouse, position, snap);
        }
        self.publish();
    }
}
