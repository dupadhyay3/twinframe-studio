//! Stream keys, in the credential store of the operating system (OUT-04).
//! They are never written to files or logs.

use keyring::{Entry, Error};

#[cfg(target_os = "linux")]
use crate::log;

fn name(destination: u64) -> String {
    format!("stream-key-{destination}")
}

fn entry(destination: u64) -> Result<Entry, Error> {
    Entry::new("TwinFrame Studio", &name(destination))
}

/// Saves the key of a destination. An empty key removes it.
pub fn save(destination: u64, key: &str) -> Result<(), String> {
    let result = entry(destination).and_then(|entry| write(&entry, key));
    #[cfg(target_os = "linux")]
    let result = match result {
        // If the store is locked instead, it can still hold an older key.
        Err(Error::PlatformFailure(_)) if !key.is_empty() => {
            log::error(
                "This desktop has no password store, so stream keys are lost when the computer \
                 restarts. Install GNOME Keyring or KWallet to keep them.",
            );
            until_restart(destination).and_then(|entry| write(&entry, key))
        }
        Ok(()) | Err(Error::PlatformFailure(_)) => {
            until_restart(destination).and_then(|entry| write(&entry, ""))
        }
        other => other,
    };
    // The details of the error could contain the key.
    result.map_err(|_: Error| {
        "The stream key could not be saved in the system's password store.".into()
    })
}

fn write(entry: &Entry, key: &str) -> Result<(), Error> {
    if !key.is_empty() {
        return entry.set_password(key);
    }
    match entry.delete_credential() {
        Err(Error::NoEntry) => Ok(()),
        other => other,
    }
}

/// In the memory of the kernel only, for desktops without a password store.
#[cfg(target_os = "linux")]
fn until_restart(destination: u64) -> Result<Entry, Error> {
    let credential = keyring::keyutils::KeyutilsCredential::new_with_target(
        None,
        "TwinFrame Studio, until restart",
        &name(destination),
    )?;
    Ok(Entry::new_with_credential(Box::new(credential)))
}

pub fn load(destination: u64) -> Option<String> {
    let key = entry(destination).and_then(|entry| entry.get_password());
    #[cfg(target_os = "linux")]
    let key = key.or_else(|_| until_restart(destination)?.get_password());
    key.ok()
}
