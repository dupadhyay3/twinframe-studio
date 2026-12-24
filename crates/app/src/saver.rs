//! Writes files on its own thread, so that a slow disk does not freeze the
//! window (UI-14).

use std::{
    collections::BTreeMap,
    path::PathBuf,
    sync::mpsc::{Receiver, Sender, channel},
    thread::JoinHandle,
};

use twinframe_core::{Collection, Preferences, Settings, StoreError, save};

pub enum File {
    Collection(Collection),
    Settings(Settings),
    Preferences(Box<Preferences>),
}

enum Job {
    Save(PathBuf, File),
    /// Answers when all earlier jobs are done.
    Flush(Sender<()>),
}

pub struct Saver {
    jobs: Option<Sender<Job>>,
    errors: Receiver<StoreError>,
    thread: Option<JoinHandle<()>>,
}

impl Saver {
    pub fn new() -> Self {
        let (jobs, inbox) = channel();
        let (report, errors) = channel();
        let thread = std::thread::spawn(move || {
            while let Ok(job) = inbox.recv() {
                // Only the newest version of each file matters.
                let mut files = BTreeMap::new();
                let mut waiting = Vec::new();
                for job in std::iter::once(job).chain(inbox.try_iter()) {
                    match job {
                        Job::Save(path, file) => {
                            files.insert(path, file);
                        }
                        Job::Flush(done) => waiting.push(done),
                    }
                }
                for (path, file) in files {
                    let result = match &file {
                        File::Collection(value) => save(&path, value),
                        File::Settings(value) => save(&path, value),
                        File::Preferences(value) => save(&path, value.as_ref()),
                    };
                    if let Err(error) = result {
                        // Nobody listens any more while the app closes.
                        let _ = report.send(error);
                    }
                }
                for done in waiting {
                    let _ = done.send(());
                }
            }
        });
        Self {
            jobs: Some(jobs),
            errors,
            thread: Some(thread),
        }
    }

    pub fn save(&self, path: PathBuf, file: File) {
        if let Some(jobs) = &self.jobs {
            // The thread only ends when `self` is dropped.
            let _ = jobs.send(Job::Save(path, file));
        }
    }

    /// Waits until everything is written.
    pub fn flush(&self) {
        let (done, wait) = channel();
        if let Some(jobs) = &self.jobs
            && jobs.send(Job::Flush(done)).is_ok()
        {
            let _ = wait.recv();
        }
    }

    pub fn error(&self) -> Option<StoreError> {
        self.errors.try_recv().ok()
    }
}

impl Drop for Saver {
    /// Waits until everything is written.
    fn drop(&mut self) {
        self.jobs = None;
        if let Some(thread) = self.thread.take()
            && thread.join().is_err()
        {
            crate::log::error("saving stopped unexpectedly");
        }
    }
}
