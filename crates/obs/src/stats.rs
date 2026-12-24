use std::{path::Path, ptr::NonNull, time::Duration};

use crate::{Obs, Source, c_text, from_c};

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

/// What a source, with its filters, costs in each frame (UX-07).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cost {
    pub processor: Duration,
    /// Stays zero where the graphics card cannot be measured.
    pub graphics: Duration,
    /// New pictures per second, for cameras and media.
    pub fps: Option<f64>,
}

impl Source {
    /// The name of the module or plugin that this kind of source comes from.
    pub fn plugin(&self) -> Option<String> {
        // SAFETY: the source is alive, so its module is loaded. The names are
        // null or valid texts.
        unsafe {
            let kind = obs_sys::obs_source_get_unversioned_id(self.as_ptr());
            let module = obs_sys::obs_source_get_module(kind);
            if module.is_null() {
                return None;
            }
            let name = from_c(obs_sys::obs_get_module_name(module));
            if name.is_empty() {
                let file = from_c(obs_sys::obs_get_module_file_name(module));
                let name = Path::new(&file).file_stem()?;
                return Some(name.to_string_lossy().into_owned());
            }
            Some(name)
        }
    }

    /// The average of the last seconds. `None` before the first measurement,
    /// see [`Obs::measure_costs`].
    pub fn cost(&self) -> Option<Cost> {
        // SAFETY: every field is a number, for which zero is valid.
        let mut result: obs_sys::profiler_result = unsafe { std::mem::zeroed() };
        // SAFETY: the source is alive and `result` is valid for writing.
        unsafe { obs_sys::source_profiler_fill_result(self.as_ptr(), &mut result) }.then(|| Cost {
            processor: Duration::from_nanos(result.tick_avg + result.render_sum),
            graphics: Duration::from_nanos(result.render_gpu_sum),
            fps: (result.async_input > 0.0).then_some(result.async_input),
        })
    }
}

impl Obs {
    /// Starts or stops measuring what each source costs. Measuring is a little
    /// work too.
    pub fn measure_costs(&self, on: bool) {
        // SAFETY: the core is running. Both only set a flag for the next frame.
        unsafe {
            obs_sys::source_profiler_enable(on);
            obs_sys::source_profiler_gpu_enable(on);
        }
    }

    /// The time that the last frames took to draw on average, and the time that
    /// there is for each.
    pub fn frame_time(&self) -> (Duration, Duration) {
        // SAFETY: the core is running.
        let (used, available) = unsafe {
            (
                obs_sys::obs_get_average_frame_time_ns(),
                obs_sys::obs_get_frame_interval_ns(),
            )
        };
        (Duration::from_nanos(used), Duration::from_nanos(available))
    }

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
