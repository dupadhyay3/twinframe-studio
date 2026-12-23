//! Safe interface to the Qt bridge in `bridge/bridge.h`.
//!
//! Qt must stay on the main thread, so none of these types can be sent.

use std::{
    cell::Cell,
    ffi::{CString, c_char, c_int, c_void},
    marker::PhantomData,
    path::Path,
};

use obs::NativeWindow;
use obs_sys::obs_source_t;

#[repr(C)]
struct RawHandlers {
    user: *mut c_void,
    select_scene: extern "C" fn(*mut c_void, c_int) -> *mut obs_source_t,
    preview_resized: extern "C" fn(*mut c_void, u32, u32),
}

// SAFETY: these match `bridge/bridge.h`.
unsafe extern "C" {
    fn tf_app_create();
    fn tf_app_destroy();
    fn tf_window_create(qml_path: *const c_char) -> bool;
    fn tf_window_show(handlers: *const RawHandlers);
    fn tf_window_close();
    fn tf_window_destroy();
    fn tf_preview_handle() -> *mut c_void;
    fn tf_native_display() -> *mut c_void;
    fn tf_preview_size(width: *mut u32, height: *mut u32);
    fn tf_dock_count() -> c_int;
    fn tf_app_run(quit_after_ms: c_int) -> c_int;
}

/// What the window asks the application to do.
pub trait Handlers {
    /// Shows a scene and returns it.
    fn select_scene(&self, index: usize) -> *mut obs_source_t;
    /// The preview has a new size, in physical pixels.
    fn preview_resized(&self, width: u32, height: u32);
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

    /// Creates the main window and the OBS frontend API for plugins. Returns
    /// `None` if the QML file does not load.
    pub fn create_window(&self, qml: &Path) -> Option<Window<'_>> {
        let qml = CString::new(qml.to_str()?).ok()?;
        // SAFETY: Qt is running and the path outlives the call.
        let loaded = unsafe { tf_window_create(qml.as_ptr()) };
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
    /// The window that `libobs` draws the preview in. Valid while `self` lives.
    pub fn preview(&self) -> NativeWindow {
        // SAFETY: the window exists.
        unsafe {
            NativeWindow {
                handle: tf_preview_handle(),
                display: tf_native_display(),
            }
        }
    }

    /// The preview size in physical pixels.
    pub fn preview_size(&self) -> (u32, u32) {
        let (mut width, mut height) = (0, 0);
        // SAFETY: the window exists and both pointers are valid for writing.
        unsafe { tf_preview_size(&mut width, &mut height) }
        (width, height)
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
            select_scene: select_scene::<H>,
            preview_resized: preview_resized::<H>,
        };
        // SAFETY: the window exists and copies `raw`. `handlers` outlives its
        // use, because `tf_window_close` forgets it.
        unsafe {
            tf_window_show(&raw);
            tf_app_run(quit_after_ms.map_or(0, c_int::from));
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

extern "C" fn select_scene<H: Handlers>(user: *mut c_void, index: c_int) -> *mut obs_source_t {
    // SAFETY: `user` is the `&H` given to `run`, which has not returned.
    let handlers = unsafe { &*user.cast::<H>() };
    handlers.select_scene(usize::try_from(index).unwrap_or(0))
}

extern "C" fn preview_resized<H: Handlers>(user: *mut c_void, width: u32, height: u32) {
    // SAFETY: as in `select_scene`.
    let handlers = unsafe { &*user.cast::<H>() };
    handlers.preview_resized(width, height);
}
