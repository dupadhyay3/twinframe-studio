use std::{
    ffi::c_char,
    ptr::{self, NonNull},
};

use crate::{Canvas, Data, Obs, c_text, from_c};

/// Encodes one canvas. Several outputs can share it.
#[derive(Debug)]
pub struct VideoEncoder {
    raw: NonNull<obs_sys::obs_encoder_t>,
    /// The encoder reads this canvas, so it must stay.
    canvas: Canvas,
}

impl VideoEncoder {
    /// `kind` is a `libobs` encoder type such as `obs_x264`.
    pub fn new(canvas: &Canvas, kind: &str, name: &str, settings: &Data) -> Option<Self> {
        let (kind, name) = (c_text(kind), c_text(name));
        // SAFETY: the core is running, and `libobs` copies the strings and settings.
        unsafe {
            let raw = NonNull::new(obs_sys::obs_video_encoder_create(
                kind.as_ptr(),
                name.as_ptr(),
                settings.as_ptr(),
                ptr::null_mut(),
            ))?;
            obs_sys::obs_encoder_set_video(raw.as_ptr(), canvas.video());
            Some(Self {
                raw,
                canvas: canvas.clone(),
            })
        }
    }

    /// The `libobs` encoder type.
    pub fn kind(&self) -> String {
        // SAFETY: the encoder is alive and the text is copied.
        unsafe { from_c(obs_sys::obs_encoder_get_id(self.raw.as_ptr())) }
    }

    pub fn is_active(&self) -> bool {
        // SAFETY: the encoder is alive.
        unsafe { obs_sys::obs_encoder_active(self.raw.as_ptr()) }
    }

    pub(crate) fn as_ptr(&self) -> *mut obs_sys::obs_encoder_t {
        self.raw.as_ptr()
    }
}

impl Clone for VideoEncoder {
    fn clone(&self) -> Self {
        // SAFETY: the encoder is alive.
        let raw = unsafe { obs_sys::obs_encoder_get_ref(self.as_ptr()) };
        Self {
            raw: NonNull::new(raw).expect("self holds a reference"),
            canvas: self.canvas.clone(),
        }
    }
}

impl Drop for VideoEncoder {
    fn drop(&mut self) {
        // SAFETY: `self` owns this reference.
        unsafe { obs_sys::obs_encoder_release(self.raw.as_ptr()) }
    }
}

/// Encodes the audio mix. Several outputs can share it.
#[derive(Debug)]
pub struct AudioEncoder {
    raw: NonNull<obs_sys::obs_encoder_t>,
    core: Obs,
}

impl AudioEncoder {
    /// `track` is the mixer track, from 0 to 5.
    pub fn new(core: &Obs, kind: &str, name: &str, settings: &Data, track: usize) -> Option<Self> {
        let (kind, name) = (c_text(kind), c_text(name));
        // SAFETY: the core is running, and `libobs` copies the strings and settings.
        unsafe {
            let raw = NonNull::new(obs_sys::obs_audio_encoder_create(
                kind.as_ptr(),
                name.as_ptr(),
                settings.as_ptr(),
                track,
                ptr::null_mut(),
            ))?;
            obs_sys::obs_encoder_set_audio(raw.as_ptr(), obs_sys::obs_get_audio());
            Some(Self {
                raw,
                core: core.clone(),
            })
        }
    }

    pub(crate) fn as_ptr(&self) -> *mut obs_sys::obs_encoder_t {
        self.raw.as_ptr()
    }
}

impl Clone for AudioEncoder {
    fn clone(&self) -> Self {
        // SAFETY: the encoder is alive.
        let raw = unsafe { obs_sys::obs_encoder_get_ref(self.as_ptr()) };
        Self {
            raw: NonNull::new(raw).expect("self holds a reference"),
            core: self.core.clone(),
        }
    }
}

impl Drop for AudioEncoder {
    fn drop(&mut self) {
        // SAFETY: `self` owns this reference.
        unsafe { obs_sys::obs_encoder_release(self.raw.as_ptr()) }
    }
}

impl Obs {
    /// The encoder types that work on this computer.
    pub fn encoder_kinds(&self) -> Vec<String> {
        let mut kinds = Vec::new();
        let mut kind: *const c_char = ptr::null();
        // SAFETY: the core is running, `kind` is writable, and the text is copied.
        unsafe {
            while obs_sys::obs_enum_encoder_types(kinds.len(), &mut kind) {
                kinds.push(from_c(kind));
            }
        }
        kinds
    }
}
