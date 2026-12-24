//! Stream keys, in the credential store of the operating system (OUT-04).
//! They are never written to files or logs.

use keyring::{Entry, Error};

fn entry(destination: u64) -> Result<Entry, Error> {
    Entry::new("TwinFrame Studio", &format!("stream-key-{destination}"))
}

/// Saves the key of a destination. An empty key removes it.
pub fn save(destination: u64, key: &str) -> Result<(), String> {
    let result = entry(destination).and_then(|entry| {
        if key.is_empty() {
            match entry.delete_credential() {
                Err(Error::NoEntry) => Ok(()),
                other => other,
            }
        } else {
            entry.set_password(key)
        }
    });
    // The details of the error could contain the key.
    result.map_err(|_| "The stream key could not be saved in the system's password store.".into())
}

pub fn load(destination: u64) -> Option<String> {
    entry(destination).ok()?.get_password().ok()
}
