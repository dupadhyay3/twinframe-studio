//! A file that exists while the app runs. It shows the next start that the app
//! crashed, and keeps a second copy from overwriting the scenes of the first.

use std::{
    fs::{self, File, TryLockError},
    path::{Path, PathBuf},
    thread,
};

const NAME: &str = "running";

#[derive(Debug)]
pub struct Running {
    path: PathBuf,
    /// Holds the lock, which the system removes even after a crash.
    file: Option<File>,
    pub crashed_before: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub struct AlreadyRunning;

impl Running {
    /// `folder` is for the settings of the app.
    pub fn start(folder: &Path) -> Result<Self, AlreadyRunning> {
        let path = folder.join(NAME);
        let crashed_before = path.exists();
        let _ = fs::create_dir_all(folder);
        // Without the file, or on a disk without locks, only this protection is
        // missing.
        let file = File::create(&path).ok();
        if let Some(file) = &file
            && matches!(file.try_lock(), Err(TryLockError::WouldBlock))
        {
            return Err(AlreadyRunning);
        }
        Ok(Self {
            path,
            file,
            crashed_before,
        })
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        if !thread::panicking() {
            // Windows removes a file only once it is closed.
            self.file = None;
            let _ = fs::remove_file(&self.path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_a_second_copy_and_a_crash() {
        let folder = std::env::temp_dir().join(format!("twinframe-running-{}", std::process::id()));
        let first = Running::start(&folder).unwrap();
        assert!(!first.crashed_before);
        assert_eq!(Running::start(&folder).unwrap_err(), AlreadyRunning);
        drop(first);
        assert!(!Running::start(&folder).unwrap().crashed_before);

        fs::write(folder.join(NAME), "").unwrap();
        assert!(Running::start(&folder).unwrap().crashed_before);
        fs::remove_dir_all(&folder).unwrap();
    }
}
