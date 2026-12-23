use std::{ffi::c_void, ptr, ptr::NonNull};

use crate::{Obs, Scene, Source, VideoSettings, c_text, flag_bits};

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
        let flags = flag_bits(ACTIVATE | MIX_AUDIO | SCENE_REF);
        // SAFETY: the core is running and `libobs` copies the name and `info`.
        let raw = unsafe { obs_sys::obs_canvas_create(name.as_ptr(), &mut info, flags) };
        let canvas = Canvas {
            raw: NonNull::new(raw)?,
            core: self.clone(),
        };
        // SAFETY: the canvas is alive.
        unsafe { obs_sys::obs_canvas_has_video(raw) }.then_some(canvas)
    }

    /// Changes the scene of several canvases in the same frame (ORI-07).
    pub fn show_together(&self, shows: &[Show]) {
        let changes: Vec<_> = shows
            .iter()
            .map(|show| {
                let source =
                    |source: Option<&Source>| source.map_or(ptr::null_mut(), Source::as_ptr);
                // SAFETY: all are alive, and `change` releases these references.
                unsafe {
                    Change {
                        canvas: obs_sys::obs_canvas_get_ref(show.canvas.as_ptr()),
                        scene: obs_sys::obs_source_get_ref(
                            show.scene.map_or(ptr::null_mut(), Scene::source),
                        ),
                        transition: obs_sys::obs_source_get_ref(source(
                            show.transition.map(|(transition, _)| transition),
                        )),
                        duration_ms: show.transition.map_or(0, |(_, duration)| duration),
                    }
                }
            })
            .collect();
        // SAFETY: `change` runs once on the graphics thread, between two frames,
        // and frees the box.
        unsafe {
            obs_sys::obs_queue_task(
                obs_sys::obs_task_type::OBS_TASK_GRAPHICS,
                Some(change),
                Box::into_raw(Box::new(changes)).cast(),
                false,
            );
        }
    }
}

/// What a canvas shows next.
#[derive(Debug, Clone, Copy)]
pub struct Show<'a> {
    pub canvas: &'a Canvas,
    pub scene: Option<&'a Scene>,
    /// The transition and its time in milliseconds, or `None` for a cut. Each
    /// canvas needs its own transition.
    pub transition: Option<(&'a Source, u32)>,
}

struct Change {
    canvas: *mut obs_sys::obs_canvas_t,
    scene: *mut obs_sys::obs_source_t,
    transition: *mut obs_sys::obs_source_t,
    duration_ms: u32,
}

extern "C" fn change(changes: *mut c_void) {
    // SAFETY: `show_together` passes a box that nothing else uses.
    let changes = unsafe { Box::from_raw(changes.cast::<Vec<Change>>()) };
    for change in *changes {
        // SAFETY: `show_together` took these references. `get_channel` returns
        // another one.
        unsafe {
            if change.transition.is_null() {
                obs_sys::obs_canvas_set_channel(change.canvas, 0, change.scene);
            } else {
                let shown = obs_sys::obs_canvas_get_channel(change.canvas, 0);
                if shown != change.transition {
                    let is_transition = !shown.is_null()
                        && obs_sys::obs_source_get_type(shown)
                            == obs_sys::obs_source_type::OBS_SOURCE_TYPE_TRANSITION;
                    if is_transition {
                        // Takes over its scene, so that the old one can go.
                        let scene = obs_sys::obs_transition_get_active_source(shown);
                        obs_sys::obs_transition_set(change.transition, scene);
                        obs_sys::obs_source_release(scene);
                    } else {
                        obs_sys::obs_transition_set(change.transition, shown);
                    }
                    obs_sys::obs_canvas_set_channel(change.canvas, 0, change.transition);
                }
                obs_sys::obs_source_release(shown);
                obs_sys::obs_transition_start(
                    change.transition,
                    obs_sys::obs_transition_mode::OBS_TRANSITION_MODE_AUTO,
                    change.duration_ms,
                    change.scene,
                );
            }
            obs_sys::obs_source_release(change.transition);
            obs_sys::obs_source_release(change.scene);
            obs_sys::obs_canvas_release(change.canvas);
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
