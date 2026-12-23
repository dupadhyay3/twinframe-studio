use std::{ffi::c_void, ptr, ptr::NonNull};

use crate::{Obs, Scene, VideoSettings, c_text};

/// A picture that scenes are drawn on. Every canvas adds to the same audio mix.
#[derive(Debug)]
pub struct Canvas {
    raw: NonNull<obs_sys::obs_canvas_t>,
    core: Obs,
}

impl Obs {
    /// The canvas that `reset_video` starts.
    pub fn main_canvas(&self) -> Canvas {
        // SAFETY: the core is running and the call returns a new reference.
        let raw = unsafe { obs_sys::obs_get_main_canvas() };
        Canvas {
            raw: NonNull::new(raw).expect("the main canvas lives as long as the core"),
            core: self.clone(),
        }
    }

    /// Adds a canvas that is shown and heard like the main one (ORI-08).
    pub fn new_canvas(&self, name: &str, settings: VideoSettings) -> Option<Canvas> {
        use obs_sys::obs_canvas_flags::{ACTIVATE, MIX_AUDIO, SCENE_REF};

        let name = c_text(name);
        let mut info = settings.info();
        // SAFETY: the core is running and `libobs` copies the name and `info`.
        let raw = unsafe {
            obs_sys::obs_canvas_create(name.as_ptr(), &mut info, ACTIVATE | MIX_AUDIO | SCENE_REF)
        };
        let canvas = Canvas {
            raw: NonNull::new(raw)?,
            core: self.clone(),
        };
        // SAFETY: the canvas is alive.
        unsafe { obs_sys::obs_canvas_has_video(raw) }.then_some(canvas)
    }

    /// Changes the scene of several canvases in the same frame (ORI-07).
    pub fn show_together(&self, scenes: &[(&Canvas, Option<&Scene>)]) {
        let change: Vec<_> = scenes
            .iter()
            .map(|(canvas, scene)| {
                // SAFETY: both are alive, and `show` releases these references.
                unsafe {
                    (
                        obs_sys::obs_canvas_get_ref(canvas.as_ptr()),
                        obs_sys::obs_source_get_ref(
                            scene.map_or(ptr::null_mut(), |scene| scene.source()),
                        ),
                    )
                }
            })
            .collect();
        // SAFETY: `show` runs once on the graphics thread, between two frames,
        // and frees the box.
        unsafe {
            obs_sys::obs_queue_task(
                obs_sys::obs_task_type::OBS_TASK_GRAPHICS,
                Some(show),
                Box::into_raw(Box::new(change)).cast(),
                false,
            );
        }
    }
}

type Change = Vec<(*mut obs_sys::obs_canvas_t, *mut obs_sys::obs_source_t)>;

extern "C" fn show(change: *mut c_void) {
    // SAFETY: `show_together` passes a box that nothing else uses.
    let change = unsafe { Box::from_raw(change.cast::<Change>()) };
    for (canvas, scene) in *change {
        // SAFETY: `show_together` took these references.
        unsafe {
            obs_sys::obs_canvas_set_channel(canvas, 0, scene);
            obs_sys::obs_source_release(scene);
            obs_sys::obs_canvas_release(canvas);
        }
    }
}

impl Canvas {
    pub fn new_scene(&self, name: &str) -> Option<Scene> {
        let name = c_text(name);
        // SAFETY: the canvas is alive and `libobs` copies the name.
        let raw = unsafe { obs_sys::obs_canvas_scene_create(self.as_ptr(), name.as_ptr()) };
        // SAFETY: the call returned a new reference.
        Some(unsafe { Scene::from_raw(NonNull::new(raw)?, self.core.clone()) })
    }

    /// The video that encoders read.
    pub(crate) fn video(&self) -> *mut obs_sys::video_t {
        // SAFETY: the canvas is alive.
        unsafe { obs_sys::obs_canvas_get_video(self.as_ptr()) }
    }

    pub fn core(&self) -> &Obs {
        &self.core
    }

    /// Changes the size or frame rate. Fails while an output uses the canvas,
    /// and for the main canvas, which has `Obs::reset_video`.
    pub fn reset(&self, settings: VideoSettings) -> bool {
        let mut info = settings.info();
        // SAFETY: the canvas is alive and `libobs` copies `info`.
        unsafe { obs_sys::obs_canvas_reset_video(self.as_ptr(), &mut info) }
    }

    /// Frames that encoders were too slow for, and all frames.
    pub fn skipped_frames(&self) -> (u32, u32) {
        let video = self.video();
        if video.is_null() {
            return (0, 0);
        }
        // SAFETY: the canvas keeps the video alive.
        unsafe {
            (
                obs_sys::video_output_get_skipped_frames(video),
                obs_sys::video_output_get_total_frames(video),
            )
        }
    }

    pub(crate) fn as_ptr(&self) -> *mut obs_sys::obs_canvas_t {
        self.raw.as_ptr()
    }
}

impl Clone for Canvas {
    fn clone(&self) -> Self {
        // SAFETY: the canvas is alive.
        let raw = unsafe { obs_sys::obs_canvas_get_ref(self.as_ptr()) };
        Self {
            raw: NonNull::new(raw).expect("self holds a reference"),
            core: self.core.clone(),
        }
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        // SAFETY: `self` owns this reference.
        unsafe { obs_sys::obs_canvas_release(self.as_ptr()) }
    }
}
