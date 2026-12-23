use std::{ffi::CString, fmt, marker::PhantomData, path::Path, ptr};

/// The running `libobs` core. Dropping it shuts the core down.
///
/// `libobs` has one global core, so only one `Obs` can exist at a time. It must
/// be shut down on the thread that started it, so `Obs` cannot be sent to
/// another thread.
#[derive(Debug)]
pub struct Obs {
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
            Ok(Self {
                _not_send: PhantomData,
            })
        } else {
            Err(StartupError::Failed)
        }
    }

    /// The version of the loaded `libobs` library.
    pub fn version(&self) -> Version {
        // SAFETY: this only returns a constant.
        Version::from_packed(unsafe { obs_sys::obs_get_version() })
    }
}

impl Drop for Obs {
    fn drop(&mut self) {
        // SAFETY: `self` proves the core is running, and `Obs` is not `Send`,
        // so this is the thread that started it.
        unsafe { obs_sys::obs_shutdown() }
    }
}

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
}
