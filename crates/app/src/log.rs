//! Log files (UX-11). The bridge writes them, because `libobs` reports through
//! a C function with variable arguments.

use std::{
    fs,
    io::{self, Read, Seek, SeekFrom},
    path::{Path, PathBuf},
};

use crate::bridge;

/// How many files stay, with the one in use.
const KEPT: usize = 10;
/// How much of the end of a file is shown.
const SHOWN_BYTES: u64 = 100_000;

/// Starts a new log file in this folder and removes the oldest ones.
pub fn open(folder: &Path) -> io::Result<PathBuf> {
    fs::create_dir_all(folder)?;
    let old = files(folder)?;
    let surplus = (old.len() + 1).saturating_sub(KEPT);
    for path in &old[..surplus] {
        // Another copy of the app can have it open.
        let _ = fs::remove_file(path);
    }
    bridge::open_log(folder).ok_or(io::ErrorKind::PermissionDenied.into())
}

/// The newest file in this folder. After a crash on Windows, this is the report
/// of `libobs`.
pub fn last(folder: &Path) -> Option<PathBuf> {
    files(folder).ok()?.pop()
}

/// Puts the reason of a Rust panic in the log file.
pub fn catch_panics() {
    let print = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic| {
        error(&panic.to_string());
        print(panic);
    }));
}

/// From old to new.
fn files(folder: &Path) -> io::Result<Vec<PathBuf>> {
    let mut files: Vec<_> = fs::read_dir(folder)?
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            name.starts_with("log ") && name.ends_with(".txt")
        })
        .collect();
    // The names start with the date.
    files.sort();
    Ok(files)
}

/// The last lines of a log file.
pub fn read_end(path: &Path) -> io::Result<String> {
    let mut file = fs::File::open(path)?;
    let start = file.metadata()?.len().saturating_sub(SHOWN_BYTES);
    file.seek(SeekFrom::Start(start))?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    let text = String::from_utf8_lossy(&bytes);
    // The first line is probably cut.
    let skipped = if start == 0 {
        0
    } else {
        text.find('\n').map_or(0, |index| index + 1)
    };
    Ok(text[skipped..].into())
}

pub fn info(text: &str) {
    bridge::log(false, text);
}

/// Never pass a text that can hold a stream key.
pub fn error(text: &str) {
    bridge::log(true, text);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shows_whole_lines_from_the_end() {
        let path = std::env::temp_dir().join(format!("twinframe-log-{}", std::process::id()));
        fs::write(&path, "short\nfile\n").unwrap();
        assert_eq!(read_end(&path).unwrap(), "short\nfile\n");
        let line = format!("{}\n", "x".repeat(999));
        fs::write(&path, line.repeat(200)).unwrap();
        let end = read_end(&path).unwrap();
        fs::remove_file(&path).unwrap();
        assert!(end.len() as u64 <= SHOWN_BYTES && end.starts_with(&line));
    }
}
