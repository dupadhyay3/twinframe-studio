use std::{path::Path, ptr::NonNull};

use crate::c_text;

/// Keeps the computer awake while it is on.
#[derive(Debug)]
pub struct KeepAwake {
    raw: NonNull<obs_sys::os_inhibit_t>,
}

impl KeepAwake {
    /// Starts turned off. The system can show the reason to the user.
    pub fn new(reason: &str) -> Option<Self> {
        let reason = c_text(reason);
        // SAFETY: `libobs` copies the text.
        NonNull::new(unsafe { obs_sys::os_inhibit_sleep_create(reason.as_ptr()) })
            .map(|raw| Self { raw })
    }

    /// Call this on the thread that made it. It does nothing if it is so already.
    pub fn set(&mut self, on: bool) {
        // SAFETY: the value is alive and not shared.
        unsafe { obs_sys::os_inhibit_sleep_set_active(self.raw.as_ptr(), on) };
    }
}

impl Drop for KeepAwake {
    fn drop(&mut self) {
        self.set(false);
        // SAFETY: `self` owns it, and it is off, as `libobs` wants.
        unsafe { obs_sys::os_inhibit_sleep_destroy(self.raw.as_ptr()) }
    }
}

/// The bytes that the user can still write to the disk of this folder. `None` if
/// the disk does not say. Can take long for a disk in the network.
pub fn free_disk_space(folder: &Path) -> Option<u64> {
    let folder = c_text(folder.to_str()?);
    // SAFETY: the text outlives the call.
    let bytes = unsafe { obs_sys::os_get_free_disk_space(folder.as_ptr()) };
    (bytes > 0).then_some(bytes)
}
