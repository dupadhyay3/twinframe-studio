use std::{ffi::CString, marker::PhantomData, ptr::NonNull};

use crate::Obs;

/// A scene on the main canvas. Dropping it removes it from the canvas.
#[derive(Debug)]
pub struct Scene<'obs> {
    raw: NonNull<obs_sys::obs_scene_t>,
    _core: PhantomData<&'obs Obs>,
}

impl<'obs> Scene<'obs> {
    /// Creates an empty scene, or returns `None` if `libobs` refuses.
    pub fn new(_core: &'obs Obs, name: &str) -> Option<Self> {
        let name = CString::new(name).ok()?;
        // SAFETY: the core is running and `libobs` copies the name.
        let raw = NonNull::new(unsafe { obs_sys::obs_scene_create(name.as_ptr()) })?;
        Some(Self {
            raw,
            _core: PhantomData,
        })
    }

    /// Fills the scene with a colour (`0xAABBGGRR`) at the canvas size.
    pub fn add_colour(&self, core: &'obs Obs, name: &str, colour: u32) -> bool {
        let Some((width, height)) = core.canvas_size() else {
            return false;
        };
        let Ok(name) = CString::new(name) else {
            return false;
        };
        // SAFETY: every pointer is valid for its call, `libobs` copies strings,
        // and the scene item keeps its own reference to the source.
        unsafe {
            let settings = obs_sys::obs_data_create();
            obs_sys::obs_data_set_int(settings, c"color".as_ptr(), i64::from(colour));
            obs_sys::obs_data_set_int(settings, c"width".as_ptr(), i64::from(width));
            obs_sys::obs_data_set_int(settings, c"height".as_ptr(), i64::from(height));
            let source = obs_sys::obs_source_create(
                c"color_source".as_ptr(),
                name.as_ptr(),
                settings,
                std::ptr::null_mut(),
            );
            obs_sys::obs_data_release(settings);
            if source.is_null() {
                return false;
            }
            let item = obs_sys::obs_scene_add(self.raw.as_ptr(), source);
            obs_sys::obs_source_release(source);
            !item.is_null()
        }
    }

    /// Shows this scene on the main canvas.
    pub fn show(&self) {
        // SAFETY: the scene is alive; the output takes its own reference.
        unsafe { obs_sys::obs_set_output_source(0, self.source()) }
    }

    /// The scene as a source, borrowed for as long as the scene lives.
    pub fn source(&self) -> *mut obs_sys::obs_source_t {
        // SAFETY: the scene is alive. This does not add a reference.
        unsafe { obs_sys::obs_scene_get_source(self.raw.as_ptr()) }
    }
}

impl Obs {
    /// Shows nothing on the main canvas and releases its scene.
    pub fn clear_scene(&self) {
        // SAFETY: the core is running; a null source clears the channel.
        unsafe { obs_sys::obs_set_output_source(0, std::ptr::null_mut()) }
    }
}

impl Drop for Scene<'_> {
    fn drop(&mut self) {
        // SAFETY: the scene is alive. The canvas holds its own reference, which
        // only `obs_source_remove` gives up; the release matches `new`.
        unsafe {
            obs_sys::obs_source_remove(self.source());
            obs_sys::obs_scene_release(self.raw.as_ptr());
        }
    }
}
