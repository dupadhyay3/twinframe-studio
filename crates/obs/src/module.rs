use std::{ffi::CString, fmt, path::Path, ptr};

use crate::Obs;

impl Obs {
    /// Adds a folder with the data files of `libobs`, for programs outside the
    /// normal folder layout. Call it before video starts.
    pub fn add_data_folder(&self, folder: &Path) -> Result<(), PluginError> {
        // `libobs` puts the file name directly after this text.
        let folder = path_to_c(&folder.join(""))?;
        // SAFETY: the core is running and `libobs` copies the path.
        unsafe { obs_sys::obs_add_data_path(folder.as_ptr()) };
        Ok(())
    }

    /// Loads the modules that ship with OBS. `libobs` finds them relative to the
    /// executable (Linux and macOS) or the working folder (Windows).
    pub fn load_core_modules(&self) -> bool {
        // SAFETY: the core is running.
        unsafe { obs_sys::obs_load_core_modules() }
    }

    /// Loads one plugin binary, with the folder that holds its data files.
    pub fn load_plugin(&self, binary: &Path, data: &Path) -> Result<(), PluginError> {
        let binary = path_to_c(binary)?;
        let data = path_to_c(data)?;
        let mut module = ptr::null_mut();
        // SAFETY: the core is running, `module` is valid for writing, and
        // `libobs` copies both paths.
        let code = unsafe { obs_sys::obs_open_module(&mut module, binary.as_ptr(), data.as_ptr()) };
        if code != 0 {
            return Err(PluginError::Open(code));
        }
        // SAFETY: `module` was just opened and is owned by `libobs`.
        if unsafe { obs_sys::obs_init_module(module) } {
            Ok(())
        } else {
            Err(PluginError::Init)
        }
    }

    /// Tells every module that loading is complete.
    pub fn post_load_modules(&self) {
        // SAFETY: the core is running.
        unsafe { obs_sys::obs_post_load_modules() }
    }
}

/// `libobs` takes UTF-8 paths on every platform.
fn path_to_c(path: &Path) -> Result<CString, PluginError> {
    let text = path.to_str().ok_or(PluginError::InvalidPath)?;
    CString::new(text).map_err(|_| PluginError::InvalidPath)
}

/// Why a plugin did not load.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginError {
    /// The path is not valid UTF-8 or contains a null character.
    InvalidPath,
    /// The file could not be opened as a plugin; holds a `MODULE_*` code.
    Open(i32),
    /// The plugin's own start-up failed.
    Init,
}

impl PluginError {
    /// The file is another kind of library.
    pub const NOT_A_PLUGIN: Self = Self::Open(obs_sys::MODULE_MISSING_EXPORTS);
}

impl fmt::Display for PluginError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::InvalidPath => "the plugin path is not valid text",
            Self::Open(obs_sys::MODULE_FAILED_TO_OPEN) => "the plugin file could not be opened",
            Self::Open(obs_sys::MODULE_MISSING_EXPORTS) => "the file is not an OBS plugin",
            Self::Open(obs_sys::MODULE_INCOMPATIBLE_VER) => "the plugin needs a newer OBS version",
            Self::Open(_) => "the plugin was refused; see the log",
            Self::Init => "the plugin did not start; see the log",
        })
    }
}

impl std::error::Error for PluginError {}
