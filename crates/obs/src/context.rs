use std::{ffi::CString, fmt, marker::PhantomData, path::Path, ptr, rc::Rc, time::Duration};

use crate::Data;

/// The running `libobs` core. Everything made from it holds a clone, so the
/// core shuts down when the last user is dropped.
///
/// `libobs` has one global core, which must be shut down on the thread that
/// started it, so `Obs` cannot be sent to another thread.
#[derive(Debug, Clone)]
pub struct Obs {
    _core: Rc<Core>,
}

#[derive(Debug)]
struct Core {
    _not_send: PhantomData<*const ()>,
}

impl Obs {
    /// Starts the core. `locale` is the language for modules, such as `en-US`.
    /// Modules keep their settings in `module_config`.
    pub fn startup(locale: &str, module_config: &Path) -> Result<Self, StartupError> {
        let locale = CString::new(locale).map_err(|_| StartupError::InvalidLocale)?;
        let module_config = module_config
            .to_str()
            .and_then(|path| CString::new(path).ok())
            .ok_or(StartupError::InvalidConfigPath)?;
        // SAFETY: both strings are valid and `libobs` copies them. The profiler
        // name store may be null.
        let started = unsafe {
            obs_sys::obs_startup(locale.as_ptr(), module_config.as_ptr(), ptr::null_mut())
        };
        if started {
            // SAFETY: the core is running. It drops the callback when it ends, and
            // the callback does not use its parameter.
            unsafe { obs_sys::obs_add_tick_callback(Some(let_sound_through), ptr::null_mut()) }
            Ok(Self {
                _core: Rc::new(Core {
                    _not_send: PhantomData,
                }),
            })
        } else {
            Err(StartupError::Failed)
        }
    }

    /// Tells the browser module that it can use the graphics card, which it
    /// still checks itself. Call this before loading modules.
    pub fn allow_browser_gpu(&self) {
        let settings = Data::new().flag("BrowserHWAccel", true);
        // SAFETY: the core is running, and `libobs` copies the settings.
        unsafe { obs_sys::obs_apply_private_data(settings.as_ptr()) }
    }

    /// Gives the program name to modules. On macOS, Chromium needs one. Call
    /// this at most once per process.
    #[cfg(target_os = "macos")]
    pub fn set_program_name(&self, name: &std::ffi::CStr) {
        // SAFETY: `libobs` copies the name.
        unsafe { obs_sys::obs_set_cmdline_args(1, [name.as_ptr()].as_ptr()) }
    }

    /// The version of the loaded `libobs` library.
    pub fn version(&self) -> Version {
        // SAFETY: this only returns a constant.
        Version::from_packed(unsafe { obs_sys::obs_get_version() })
    }
}

impl Drop for Core {
    fn drop(&mut self) {
        // SAFETY: this is the last user of the core, and `Rc` is not `Send`, so
        // this is the thread that started it. Tasks and sources that are still
        // queued hold references, so they must finish first.
        unsafe {
            if obs_sys::obs_get_video_info(&mut crate::video::empty_info()) {
                obs_sys::obs_queue_task(
                    obs_sys::obs_task_type::OBS_TASK_GRAPHICS,
                    Some(no_task),
                    ptr::null_mut(),
                    true,
                );
            }
            obs_sys::obs_wait_for_destroy_queue();
            obs_sys::obs_shutdown();
        }
    }
}

/// `libobs` holds a lock while it draws, and the audio thread needs it for each
/// 21 ms of sound. If drawing takes so long that there is no time between two
/// frames, the sound gets only one turn for each frame and falls behind without
/// end. This runs on the graphics thread before each frame, without that lock.
extern "C" fn let_sound_through(_: *mut std::ffi::c_void, seconds: f32) {
    // SAFETY: the core is running.
    let interval = unsafe { obs_sys::obs_get_frame_interval_ns() };
    if is_late(seconds, interval) {
        // Enough for several turns, and little for a frame that is late anyway.
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// Whether frames were left out since the last one.
fn is_late(seconds: f32, interval_ns: u64) -> bool {
    f64::from(seconds) * 1e9 > interval_ns as f64 * 1.5
}

extern "C" fn no_task(_: *mut std::ffi::c_void) {}

/// A `libobs` version.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version {
    pub major: u8,
    pub minor: u8,
    pub patch: u16,
}

impl Version {
    /// Unpacks the format of `MAKE_SEMANTIC_VERSION` in `obs-config.h`.
    fn from_packed(packed: u32) -> Self {
        let [major, minor, patch @ ..] = packed.to_be_bytes();
        Self {
            major,
            minor,
            patch: u16::from_be_bytes(patch),
        }
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

/// Why the core did not start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartupError {
    /// The locale contains a null character.
    InvalidLocale,
    /// The config path is not valid UTF-8 or contains a null character.
    InvalidConfigPath,
    /// `libobs` refused to start: it is already running, or its log says why.
    Failed,
}

impl fmt::Display for StartupError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::InvalidLocale => "the locale contains a null character",
            Self::InvalidConfigPath => "the plugin settings path is not valid text",
            Self::Failed => "libobs did not start; it may already be running",
        })
    }
}

impl std::error::Error for StartupError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unpacks_version() {
        let version = Version::from_packed(0x2101_0203);
        assert_eq!((version.major, version.minor, version.patch), (33, 1, 515));
        assert_eq!(version.to_string(), "33.1.515");
    }

    #[test]
    fn knows_late_frames() {
        assert!(!is_late(1.0 / 60.0, 16_666_666));
        assert!(is_late(2.0 / 60.0, 16_666_666));
        assert!(!is_late(1.0 / 30.0, 33_333_333));
    }
}
