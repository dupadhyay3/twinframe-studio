use std::ptr::NonNull;

use crate::{Obs, c_text, from_c};

/// Measures the CPU use of this process.
#[derive(Debug)]
pub struct CpuMeter {
    raw: NonNull<obs_sys::os_cpu_usage_info_t>,
}

impl CpuMeter {
    pub fn new() -> Option<Self> {
        // SAFETY: this only allocates and reads clocks.
        NonNull::new(unsafe { obs_sys::os_cpu_usage_info_start() }).map(|raw| Self { raw })
    }

    /// Per cent of the whole processor since the last call.
    pub fn percent(&mut self) -> f64 {
        // SAFETY: the meter is alive and not shared.
        unsafe { obs_sys::os_cpu_usage_info_query(self.raw.as_ptr()) }
    }
}

impl Drop for CpuMeter {
    fn drop(&mut self) {
        // SAFETY: `self` owns the meter.
        unsafe { obs_sys::os_cpu_usage_info_destroy(self.raw.as_ptr()) }
    }
}

/// The memory that this process uses, in bytes.
pub fn memory_use() -> u64 {
    // SAFETY: this only reads a counter.
    unsafe { obs_sys::os_get_proc_resident_size() }
}

impl Obs {
    /// A file name with the local date and time, in the format of
    /// `os_generate_formatted_filename`, such as `%CCYY-%MM-%DD %hh-%mm-%ss`.
    pub fn dated_file_name(&self, format: &str, extension: &str) -> String {
        let (format, extension) = (c_text(format), c_text(extension));
        // SAFETY: the core is running, which the function needs. The strings are
        // valid; the result is copied and then freed.
        unsafe {
            let name =
                obs_sys::os_generate_formatted_filename(extension.as_ptr(), true, format.as_ptr());
            let copy = from_c(name);
            obs_sys::bfree(name.cast());
            copy
        }
    }

    /// Frames that were drawn too late, and all frames.
    pub fn lagged_frames(&self) -> (u32, u32) {
        // SAFETY: the core is running.
        unsafe {
            (
                obs_sys::obs_get_lagged_frames(),
                obs_sys::obs_get_total_frames(),
            )
        }
    }
}
