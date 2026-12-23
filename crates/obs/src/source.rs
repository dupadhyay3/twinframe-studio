use std::ptr::{self, NonNull};

use crate::{Data, Obs, c_text, from_c};

/// A camera, image or other input.
#[derive(Debug)]
pub struct Source {
    raw: NonNull<obs_sys::obs_source_t>,
    core: Obs,
}

impl Source {
    /// Creates a source of a `libobs` type such as `image_source`. Returns
    /// `None` if no loaded module has that type.
    pub fn new(core: &Obs, kind: &str, name: &str, settings: &Data) -> Option<Self> {
        if !core.has_source_kind(kind) {
            return None;
        }
        let (kind, name) = (c_text(kind), c_text(name));
        // SAFETY: the core is running and `libobs` copies the strings and settings.
        let raw = unsafe {
            obs_sys::obs_source_create(
                kind.as_ptr(),
                name.as_ptr(),
                settings.as_ptr(),
                ptr::null_mut(),
            )
        };
        Some(Self {
            raw: NonNull::new(raw)?,
            core: core.clone(),
        })
    }

    /// Changes the given settings and keeps the others.
    pub fn update(&self, settings: &Data) {
        // SAFETY: the source is alive.
        unsafe { obs_sys::obs_source_update(self.as_ptr(), settings.as_ptr()) }
    }

    /// Replaces every setting.
    pub fn reset(&self, settings: &Data) {
        // SAFETY: the source is alive.
        unsafe { obs_sys::obs_source_reset_settings(self.as_ptr(), settings.as_ptr()) }
    }

    pub fn settings(&self) -> Data {
        // SAFETY: the source is alive and the call returns a new reference.
        unsafe { Data::from_raw(obs_sys::obs_source_get_settings(self.as_ptr())) }
    }

    pub fn set_name(&self, name: &str) {
        let name = c_text(name);
        // SAFETY: the source is alive and `libobs` copies the name.
        unsafe { obs_sys::obs_source_set_name(self.as_ptr(), name.as_ptr()) }
    }

    /// Sets the linear volume, where 1.0 is unchanged.
    pub fn set_volume(&self, volume: f32) {
        // SAFETY: the source is alive.
        unsafe { obs_sys::obs_source_set_volume(self.as_ptr(), volume) }
    }

    pub fn set_muted(&self, muted: bool) {
        // SAFETY: the source is alive.
        unsafe { obs_sys::obs_source_set_muted(self.as_ptr(), muted) }
    }

    pub fn has_audio(&self) -> bool {
        // SAFETY: the source is alive.
        let flags = unsafe { obs_sys::obs_source_get_output_flags(self.as_ptr()) };
        flags & obs_sys::OBS_SOURCE_AUDIO != 0
    }

    /// The current picture size; zero while there is no picture.
    pub fn size(&self) -> (u32, u32) {
        // SAFETY: the source is alive.
        unsafe {
            (
                obs_sys::obs_source_get_width(self.as_ptr()),
                obs_sys::obs_source_get_height(self.as_ptr()),
            )
        }
    }

    pub(crate) fn core(&self) -> &Obs {
        &self.core
    }

    pub fn as_ptr(&self) -> *mut obs_sys::obs_source_t {
        self.raw.as_ptr()
    }
}

impl Drop for Source {
    fn drop(&mut self) {
        // SAFETY: the source is alive. `obs_source_remove` makes other holders
        // let go; the release matches `new`.
        unsafe {
            obs_sys::obs_source_remove(self.as_ptr());
            obs_sys::obs_source_release(self.as_ptr());
        }
    }
}

impl Obs {
    /// Whether a loaded module provides this source type.
    pub fn has_source_kind(&self, kind: &str) -> bool {
        let kind = c_text(kind);
        // SAFETY: the core is running.
        !unsafe { obs_sys::obs_source_get_display_name(kind.as_ptr()) }.is_null()
    }

    /// The newest version of a source type, such as `color_source_v3` for
    /// `color_source`, or `None` if no loaded module provides it.
    pub fn latest_source_kind(&self, kind: &str) -> Option<String> {
        let kind = c_text(kind);
        // SAFETY: the core is running and the returned text is copied.
        let latest = unsafe { from_c(obs_sys::obs_get_latest_input_type_id(kind.as_ptr())) };
        (!latest.is_empty()).then_some(latest)
    }

    /// The name of a source type in the interface language.
    pub fn source_kind_name(&self, kind: &str) -> String {
        let kind = c_text(kind);
        // SAFETY: the core is running and the returned text is copied.
        unsafe { from_c(obs_sys::obs_source_get_display_name(kind.as_ptr())) }
    }

    /// Plays a source in every scene, on a main canvas channel from 1 to 6.
    /// `None` empties the channel.
    pub fn set_global_audio(&self, channel: u32, source: Option<&Source>) {
        assert!((1..=6).contains(&channel), "channel 0 is for scenes");
        let source = source.map_or(ptr::null_mut(), Source::as_ptr);
        // SAFETY: the core is running; the channel takes its own reference.
        unsafe { obs_sys::obs_set_output_source(channel, source) }
    }
}
