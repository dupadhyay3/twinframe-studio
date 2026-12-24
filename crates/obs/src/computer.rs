use std::{path::Path, ptr::NonNull};

use crate::c_text;

/// Whether a graphics card draws, as far as the system tells before `libobs`
/// starts drawing. On Linux without one, web page sources stay empty if Chromium
/// shares its pictures: the drawing library says that it can take them, but
/// Chromium cannot make them.
pub fn has_graphics_card() -> bool {
    #[cfg(target_os = "linux")]
    return std::fs::read_dir("/dev/dri").is_ok_and(|devices| {
        devices.flatten().any(|device| {
            let is_card = device.file_name().to_string_lossy().starts_with("renderD");
            // The user may not be allowed to use it.
            is_card
                && std::fs::File::options()
                    .read(true)
                    .write(true)
                    .open(device.path())
                    .is_ok()
        })
    });
    #[cfg(not(target_os = "linux"))]
    true
}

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
