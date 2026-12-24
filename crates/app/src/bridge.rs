//! Safe interface to the Qt bridge in `bridge/bridge.h`.
//!
//! Qt must stay on the main thread, so none of these types can be sent.

use std::{
    cell::Cell,
    ffi::{CStr, CString, c_char, c_int, c_void},
    marker::PhantomData,
    path::{Path, PathBuf},
};

use obs::{NativeWindow, Picture};
use obs_sys::{obs_canvas_t, obs_output_t, obs_source_t};
use serde_json::{Map, Value};
use twinframe_core::{Layout, Look, Point, Theme, WebPage};

use crate::app::Mouse;

#[repr(C)]
struct RawHandlers {
    user: *mut c_void,
    command: extern "C" fn(*mut c_void, *const c_char),
    tick: extern "C" fn(*mut c_void),
    preview_resized: extern "C" fn(*mut c_void, c_int, u32, u32),
    preview_shown: extern "C" fn(*mut c_void, c_int, bool),
    preview_mouse: extern "C" fn(*mut c_void, c_int, c_int, f32, f32, bool),
}

/// What plugins see through the OBS frontend API.
#[repr(C)]
struct RawFrontendState {
    scenes: *const *mut obs_source_t,
    scene_count: usize,
    current_scene: usize,
    studio: bool,
    preview_scene: usize,
    streaming: *mut obs_output_t,
    recording: *mut obs_output_t,
    recording_paused: bool,
    previews_paused: bool,
    has_replay: bool,
    has_camera: bool,
    replay: *mut obs_output_t,
    camera: *mut obs_output_t,
    recording_folder: *const c_char,
    screenshot: *const c_char,
    canvases: [*mut obs_canvas_t; 2],
    transition: *const c_char,
    transition_ms: c_int,
    collections: *const *const c_char,
    collection: *const c_char,
    profiles: *const *const c_char,
    profile: *const c_char,
}

#[repr(C)]
struct RawPage {
    id: u32,
    name: *const c_char,
    address: *const c_char,
}

// SAFETY: these match `bridge/bridge.h`.
unsafe extern "C" {
    fn tf_log_open(folder: *const c_char) -> *const c_char;
    fn tf_log(is_error: bool, text: *const c_char);
    fn tf_app_create();
    fn tf_show_error(text: *const c_char);
    fn tf_app_destroy();
    fn tf_window_create(
        qml_path: *const c_char,
        safe_mode: bool,
        plugin_folder: *const c_char,
        profile: *const c_char,
    ) -> bool;
    fn tf_load_plugin_data(json: *const c_char);
    fn tf_save_plugin_data(json: *const c_char) -> *const c_char;
    fn tf_window_show(handlers: *const RawHandlers);
    fn tf_set_look(theme: c_int, text_percent: c_int);
    fn tf_window_restore(state: *const c_char);
    fn tf_has_browser() -> bool;
    fn tf_set_pages(pages: *const RawPage, count: usize);
    fn tf_set_compact(on: bool);
    fn tf_window_close();
    fn tf_window_destroy();
    fn tf_update(json: *const c_char);
    fn tf_update_levels(json: *const c_char);
    fn tf_update_frontend(state: *const RawFrontendState);
    fn tf_preview_handle(layout: c_int) -> *mut c_void;
    fn tf_native_display() -> *mut c_void;
    fn tf_preview_size(layout: c_int, width: *mut u32, height: *mut u32);
    fn tf_interact(source: *mut obs_source_t);
    fn tf_save_picture(file: *const c_char, pixels: *const u8, width: u32, height: u32) -> bool;
    fn tf_dock_count() -> c_int;
    fn tf_app_run(quit_after_ms: c_int) -> c_int;
}

/// Sends all messages to a new file in this folder, also those of `libobs` and
/// Qt. Returns the file.
pub fn open_log(folder: &Path) -> Option<PathBuf> {
    let folder = CString::new(folder.to_str()?).ok()?;
    // SAFETY: the folder outlives the call. The result is null or a valid text.
    unsafe {
        let path = tf_log_open(folder.as_ptr());
        (!path.is_null()).then(|| CStr::from_ptr(path).to_string_lossy().as_ref().into())
    }
}

pub fn log(is_error: bool, text: &str) {
    let text = c_text(text);
    // SAFETY: the text outlives the call, which any thread can make.
    unsafe { tf_log(is_error, text.as_ptr()) }
}

/// Writes a picture in the format of the file name. Any thread can do this.
pub fn save_picture(file: &Path, picture: &Picture) -> bool {
    let Some(name) = file.to_str().and_then(|name| CString::new(name).ok()) else {
        return false;
    };
    let size = picture.width as usize * picture.height as usize * 4;
    assert_eq!(picture.pixels.len(), size, "a pixel has 4 bytes");
    // SAFETY: the name and the pixels outlive the call, and the size is right.
    unsafe {
        tf_save_picture(
            name.as_ptr(),
            picture.pixels.as_ptr(),
            picture.width,
            picture.height,
        )
    }
}

/// What the window asks the application to do. Any of these can be called again
/// while the application updates the window.
pub trait Handlers {
    /// A command from the interface or a plugin, as JSON.
    fn command(&self, json: &str);
    /// The window has closed. Plugins still run.
    fn closing(&self);
    /// Runs about 30 times a second.
    fn tick(&self);
    /// A preview has a new size, in physical pixels.
    fn preview_resized(&self, layout: Layout, width: u32, height: u32);
    fn preview_shown(&self, layout: Layout, shown: bool);
    /// The mouse is at a position in a preview, in physical pixels.
    fn preview_mouse(&self, layout: Layout, mouse: Mouse, position: Point, snap: bool);
}

/// What plugins see through the OBS frontend API.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frontend {
    pub scenes: Vec<*mut obs_source_t>,
    pub current_scene: usize,
    /// The edited scene, in Studio Mode.
    pub preview_scene: Option<usize>,
    /// One running output of each kind, or null.
    pub streaming: *mut obs_output_t,
    pub recording: *mut obs_output_t,
    pub recording_paused: bool,
    pub previews_paused: bool,
    /// Whether these could start, or have done so.
    pub has_replay: bool,
    pub has_camera: bool,
    pub replay: *mut obs_output_t,
    pub camera: *mut obs_output_t,
    pub recording_folder: String,
    pub screenshot: String,
    pub canvases: [*mut obs_canvas_t; 2],
    pub transition: String,
    pub transition_ms: u32,
    pub collections: Vec<String>,
    pub collection: String,
    pub profiles: Vec<String>,
    pub profile: String,
}

/// The Qt application.
pub struct QtApp {
    _not_send: PhantomData<*const ()>,
}

impl QtApp {
    /// Starts Qt. Do this before starting `libobs`.
    ///
    /// # Panics
    ///
    /// Panics if called twice: Qt allows one application per process.
    pub fn new() -> Self {
        thread_local!(static CREATED: Cell<bool> = const { Cell::new(false) });
        assert!(!CREATED.replace(true), "Qt was already started");
        // SAFETY: called once, on the thread that will run Qt.
        unsafe { tf_app_create() }
        Self {
            _not_send: PhantomData,
        }
    }

    /// Shows a problem and waits until the user has closed the message.
    pub fn show_error(&self, text: &str) {
        let text = c_text(text);
        // SAFETY: Qt is running and copies the text.
        unsafe { tf_show_error(text.as_ptr()) }
    }

    /// Creates the main window and the OBS frontend API for plugins, which keep
    /// their settings in `plugin_folder`. Returns `None` if the QML file does not
    /// load.
    pub fn create_window(
        &self,
        qml: &Path,
        safe_mode: bool,
        plugin_folder: &Path,
        profile: &str,
    ) -> Option<Window<'_>> {
        let qml = CString::new(qml.to_str()?).ok()?;
        let folder = CString::new(plugin_folder.to_str()?).ok()?;
        let profile = c_text(profile);
        // SAFETY: Qt is running and the texts outlive the call.
        let loaded =
            unsafe { tf_window_create(qml.as_ptr(), safe_mode, folder.as_ptr(), profile.as_ptr()) };
        // Also destroys the window when the QML failed.
        let window = Window { _app: PhantomData };
        loaded.then_some(window)
    }
}

impl Drop for QtApp {
    fn drop(&mut self) {
        // SAFETY: windows borrow `self`, so they are already gone.
        unsafe { tf_app_destroy() }
    }
}

/// The main window.
pub struct Window<'app> {
    _app: PhantomData<&'app QtApp>,
}

impl Window<'_> {
    /// The window that `libobs` draws a preview in. Valid while `self` lives.
    pub fn preview(&self, layout: Layout) -> NativeWindow {
        // SAFETY: the window exists.
        unsafe {
            NativeWindow {
                handle: tf_preview_handle(layout as c_int),
                display: tf_native_display(),
            }
        }
    }

    /// The preview size in physical pixels.
    pub fn preview_size(&self, layout: Layout) -> (u32, u32) {
        let (mut width, mut height) = (0, 0);
        // SAFETY: the window exists and both pointers are valid for writing.
        unsafe { tf_preview_size(layout as c_int, &mut width, &mut height) }
        (width, height)
    }

    /// Colours and text size of the menus, dialogs and plugin docks. The QML
    /// gets them with the state.
    pub fn set_look(&self, look: Look) {
        let theme = match look.theme {
            Theme::System => 0,
            Theme::Dark => 1,
            Theme::Light => 2,
        };
        // SAFETY: Qt is running.
        unsafe { tf_set_look(theme, look.text_percent.cast_signed()) }
    }

    /// Puts the window and the docks where they were. Call this after loading
    /// plugins. The place comes back in [`Command::SaveWindow`].
    ///
    /// [`Command::SaveWindow`]: crate::command::Command::SaveWindow
    pub fn restore(&self, state: &str) {
        let state = c_text(state);
        // SAFETY: the window exists and copies the text.
        unsafe { tf_window_restore(state.as_ptr()) }
    }

    /// Whether web pages can be shown. Call this after loading modules.
    pub fn has_browser(&self) -> bool {
        // SAFETY: `libobs` is running while the window exists.
        unsafe { tf_has_browser() }
    }

    /// Shows a dock for each of these web pages, and no others.
    pub fn set_pages(&self, pages: &[WebPage]) {
        let texts: Vec<_> = pages
            .iter()
            .map(|page| (c_text(&page.name), c_text(&page.address)))
            .collect();
        let raw: Vec<_> = pages
            .iter()
            .zip(&texts)
            .map(|(page, (name, address))| RawPage {
                id: page.id,
                name: name.as_ptr(),
                address: address.as_ptr(),
            })
            .collect();
        // SAFETY: the window exists and copies the pages.
        unsafe { tf_set_pages(raw.as_ptr(), raw.len()) }
    }

    /// Makes the window small, or gives it its place back.
    pub fn set_compact(&self, on: bool) {
        // SAFETY: the window exists.
        unsafe { tf_set_compact(on) }
    }

    /// Gives the interface the changed parts of its state, as a JSON object.
    pub fn update(&self, json: &str) {
        let json = c_text(json);
        // SAFETY: the window exists and copies the text.
        unsafe { tf_update(json.as_ptr()) }
    }

    pub fn update_levels(&self, json: &str) {
        let json = c_text(json);
        // SAFETY: the window exists and copies the text.
        unsafe { tf_update_levels(json.as_ptr()) }
    }

    /// Gives plugins what they kept with a scene collection. Call this before
    /// creating its sources.
    pub fn load_plugin_data(&self, data: &Map<String, Value>) {
        let json = c_text(&Value::Object(data.clone()).to_string());
        // SAFETY: the window exists and copies the text.
        unsafe { tf_load_plugin_data(json.as_ptr()) }
    }

    /// This data with what plugins want to keep now. `None` if a plugin gave
    /// something that is no JSON.
    pub fn save_plugin_data(&self, data: &Map<String, Value>) -> Option<Map<String, Value>> {
        let json = c_text(&Value::Object(data.clone()).to_string());
        // SAFETY: the window exists, and the result is valid until the next call.
        let json = unsafe {
            let json = tf_save_plugin_data(json.as_ptr());
            CStr::from_ptr(json).to_string_lossy()
        };
        serde_json::from_str(&json).ok()
    }

    /// Tells plugins what changed.
    ///
    /// # Safety
    ///
    /// The scenes, outputs and canvases must be alive.
    pub unsafe fn update_frontend(&self, state: &Frontend) {
        let list = |names: &[String]| names.iter().map(|name| c_text(name)).collect::<Vec<_>>();
        let pointers = |names: &[CString]| {
            let names = names.iter().map(|name| name.as_ptr());
            names.chain([std::ptr::null()]).collect::<Vec<_>>()
        };
        let (collections, profiles) = (list(&state.collections), list(&state.profiles));
        let (collections, profiles) = (
            (pointers(&collections), collections),
            (pointers(&profiles), profiles),
        );
        let folder = c_text(&state.recording_folder);
        let (collection, profile) = (c_text(&state.collection), c_text(&state.profile));
        let transition = c_text(&state.transition);
        let screenshot = c_text(&state.screenshot);
        let raw = RawFrontendState {
            scenes: state.scenes.as_ptr(),
            scene_count: state.scenes.len(),
            current_scene: state.current_scene,
            studio: state.preview_scene.is_some(),
            preview_scene: state.preview_scene.unwrap_or(0),
            streaming: state.streaming,
            recording: state.recording,
            recording_paused: state.recording_paused,
            previews_paused: state.previews_paused,
            has_replay: state.has_replay,
            has_camera: state.has_camera,
            replay: state.replay,
            camera: state.camera,
            recording_folder: folder.as_ptr(),
            screenshot: screenshot.as_ptr(),
            canvases: state.canvases,
            transition: transition.as_ptr(),
            transition_ms: state.transition_ms.cast_signed(),
            collections: collections.0.as_ptr(),
            collection: collection.as_ptr(),
            profiles: profiles.0.as_ptr(),
            profile: profile.as_ptr(),
        };
        // SAFETY: the window exists. The caller guarantees the scenes, outputs and
        // canvases, and the window takes its own references and copies the texts.
        unsafe { tf_update_frontend(&raw) }
    }

    /// Shows a source in a window of its own, where the user can click in it.
    pub fn interact(&self, source: &obs::Source) {
        // SAFETY: the window exists and takes its own reference.
        unsafe { tf_interact(source.as_ptr()) }
    }

    /// The number of docks that plugins added.
    pub fn dock_count(&self) -> usize {
        // SAFETY: the window exists.
        usize::try_from(unsafe { tf_dock_count() }).unwrap_or(0)
    }

    /// Shows the window and runs until it closes. Then plugins are told to
    /// exit and their docks are removed. `quit_after_ms` closes it early.
    pub fn run<H: Handlers>(&self, handlers: &H, quit_after_ms: Option<u16>) {
        let raw = RawHandlers {
            user: std::ptr::from_ref(handlers).cast_mut().cast(),
            command: command::<H>,
            tick: tick::<H>,
            preview_resized: preview_resized::<H>,
            preview_shown: preview_shown::<H>,
            preview_mouse: preview_mouse::<H>,
        };
        // SAFETY: the window exists and copies `raw`. `handlers` outlives its
        // use, because `tf_window_close` forgets it.
        unsafe {
            tf_window_show(&raw);
            tf_app_run(quit_after_ms.map_or(0, c_int::from));
            handlers.closing();
            tf_window_close();
        }
    }
}

impl Drop for Window<'_> {
    fn drop(&mut self) {
        // SAFETY: this matches `tf_window_create`.
        unsafe { tf_window_destroy() }
    }
}

// A panic in these functions aborts instead of unwinding into C++, because they
// are `extern "C"` (TEC-05).

/// # Safety
///
/// `user` must come from [`Window::run`], which must not have returned.
unsafe fn handlers<'a, H: Handlers>(user: *mut c_void) -> &'a H {
    // SAFETY: guaranteed by the caller.
    unsafe { &*user.cast::<H>() }
}

fn layout(index: c_int) -> Layout {
    if index == 0 {
        Layout::Horizontal
    } else {
        Layout::Vertical
    }
}

/// Empty if the text has a null character, which JSON never has.
fn c_text(text: &str) -> CString {
    CString::new(text).unwrap_or_default()
}

extern "C" fn command<H: Handlers>(user: *mut c_void, json: *const c_char) {
    // SAFETY: the bridge passes the `user` of `run` and a valid string.
    let (handlers, json) = unsafe { (handlers::<H>(user), CStr::from_ptr(json)) };
    handlers.command(&json.to_string_lossy());
}

extern "C" fn tick<H: Handlers>(user: *mut c_void) {
    // SAFETY: the bridge passes the `user` of `run`.
    unsafe { handlers::<H>(user) }.tick();
}

extern "C" fn preview_resized<H: Handlers>(
    user: *mut c_void,
    index: c_int,
    width: u32,
    height: u32,
) {
    // SAFETY: the bridge passes the `user` of `run`.
    unsafe { handlers::<H>(user) }.preview_resized(layout(index), width, height);
}

extern "C" fn preview_shown<H: Handlers>(user: *mut c_void, index: c_int, shown: bool) {
    // SAFETY: the bridge passes the `user` of `run`.
    unsafe { handlers::<H>(user) }.preview_shown(layout(index), shown);
}

extern "C" fn preview_mouse<H: Handlers>(
    user: *mut c_void,
    index: c_int,
    action: c_int,
    x: f32,
    y: f32,
    snap: bool,
) {
    let mouse = match action {
        0 => Mouse::Press,
        1 => Mouse::Move,
        _ => Mouse::Release,
    };
    // SAFETY: the bridge passes the `user` of `run`.
    unsafe { handlers::<H>(user) }.preview_mouse(layout(index), mouse, (x, y), snap);
}
