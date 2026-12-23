use std::ptr::NonNull;

use crate::{c_text, from_c};

/// Settings of a source, encoder or output.
#[derive(Debug)]
pub struct Data {
    raw: NonNull<obs_sys::obs_data_t>,
}

impl Data {
    pub fn new() -> Self {
        // SAFETY: this only allocates.
        let raw = unsafe { obs_sys::obs_data_create() };
        Self {
            raw: NonNull::new(raw).expect("libobs aborts when out of memory"),
        }
    }

    /// Reads a JSON object, or returns `None` if it is not one.
    pub fn from_json(json: &str) -> Option<Self> {
        let json = c_text(json);
        // SAFETY: `libobs` copies what it needs.
        let raw = unsafe { obs_sys::obs_data_create_from_json(json.as_ptr()) };
        NonNull::new(raw).map(|raw| Self { raw })
    }

    /// Takes over a reference that `libobs` returned.
    ///
    /// # Safety
    ///
    /// `raw` must be null or carry a reference that nobody else releases.
    pub(crate) unsafe fn from_raw(raw: *mut obs_sys::obs_data_t) -> Self {
        NonNull::new(raw).map_or_else(Self::new, |raw| Self { raw })
    }

    /// The values that were set, without defaults.
    pub fn to_json(&self) -> String {
        // SAFETY: the data is alive and the returned text is copied.
        unsafe { from_c(obs_sys::obs_data_get_json(self.raw.as_ptr())) }
    }

    /// Every value, with defaults for those that were not set.
    pub fn to_json_with_defaults(&self) -> String {
        // SAFETY: the data is alive and the returned text is copied.
        unsafe { from_c(obs_sys::obs_data_get_json_with_defaults(self.raw.as_ptr())) }
    }

    pub fn text(self, name: &str, value: &str) -> Self {
        let (name, value) = (c_text(name), c_text(value));
        // SAFETY: the data is alive and `libobs` copies the strings.
        unsafe { obs_sys::obs_data_set_string(self.raw.as_ptr(), name.as_ptr(), value.as_ptr()) }
        self
    }

    pub fn int(self, name: &str, value: i64) -> Self {
        let name = c_text(name);
        // SAFETY: the data is alive and `libobs` copies the name.
        unsafe { obs_sys::obs_data_set_int(self.raw.as_ptr(), name.as_ptr(), value) }
        self
    }

    pub fn flag(self, name: &str, value: bool) -> Self {
        let name = c_text(name);
        // SAFETY: the data is alive and `libobs` copies the name.
        unsafe { obs_sys::obs_data_set_bool(self.raw.as_ptr(), name.as_ptr(), value) }
        self
    }

    pub(crate) fn as_ptr(&self) -> *mut obs_sys::obs_data_t {
        self.raw.as_ptr()
    }
}

impl Default for Data {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for Data {
    fn drop(&mut self) {
        // SAFETY: `self` owns this reference.
        unsafe { obs_sys::obs_data_release(self.raw.as_ptr()) }
    }
}
