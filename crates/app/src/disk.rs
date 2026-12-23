//! Watches the space on the disk with the recordings.

use std::{
    path::PathBuf,
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

const PAUSE: Duration = Duration::from_secs(10);
/// About an hour of video in good quality.
const LOW: u64 = 3 << 30;
/// Leaves room to complete the files, and for the rest of the computer.
const FULL: u64 = 300 << 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shortage {
    /// Told once for each recording.
    Low,
    /// Recording has to stop.
    Full,
}

#[derive(Debug, Default)]
pub struct DiskWatch {
    /// A disk in the network can take long to answer.
    check: Option<JoinHandle<Option<u64>>>,
    next: Option<Instant>,
    was_told: bool,
    /// In bytes, while something is recorded.
    pub free: Option<u64>,
}

impl DiskWatch {
    /// `folder` is where files are written now, if any.
    pub fn tick(&mut self, folder: Option<PathBuf>) -> Option<Shortage> {
        let Some(folder) = folder else {
            *self = Self::default();
            return None;
        };
        if let Some(check) = self.check.take_if(|check| check.is_finished()) {
            self.free = check.join().ok().flatten();
            return self.judge();
        }
        let now = Instant::now();
        if self.check.is_none() && self.next.is_none_or(|next| now >= next) {
            self.next = Some(now + PAUSE);
            self.check = Some(thread::spawn(move || obs::free_disk_space(&folder)));
        }
        None
    }

    pub fn is_full(&self) -> bool {
        self.free.is_some_and(|free| free < FULL)
    }

    fn judge(&mut self) -> Option<Shortage> {
        let free = self.free?;
        if self.is_full() {
            Some(Shortage::Full)
        } else if free < LOW && !self.was_told {
            self.was_told = true;
            Some(Shortage::Low)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn warns_once_and_then_stops() {
        let mut watch = DiskWatch::default();
        let mut judge = |free| {
            watch.free = free;
            watch.judge()
        };
        assert_eq!(judge(None), None);
        assert_eq!(judge(Some(50 << 30)), None);
        assert_eq!(judge(Some(2 << 30)), Some(Shortage::Low));
        assert_eq!(judge(Some(1 << 30)), None);
        assert_eq!(judge(Some(100 << 20)), Some(Shortage::Full));
    }

    #[test]
    fn measures_only_while_recording() {
        let mut watch = DiskWatch::default();
        let start = Instant::now();
        while watch.free.is_none() && start.elapsed() < Duration::from_secs(10) {
            watch.tick(Some(std::env::temp_dir()));
            thread::sleep(Duration::from_millis(5));
        }
        assert!(watch.free.is_some());
        watch.tick(None);
        assert_eq!(watch.free, None);
    }
}
