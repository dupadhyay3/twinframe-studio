//! Stream keys and accounts, in the credential store of the operating system
//! (OUT-04, ACC-02). They are never written to files or logs.

use std::collections::BTreeSet;

use keyring::{Entry, Error};

#[cfg(target_os = "linux")]
use crate::log;

fn name(destination: u64) -> String {
    format!("stream-key-{destination}")
}

fn entry(name: &str) -> Result<Entry, Error> {
    Entry::new("TwinFrame Studio", name)
}

/// Saves the key of a destination. An empty key removes it.
pub fn save(destination: u64, key: &str) -> Result<(), String> {
    save_secret(&name(destination), key)
}

/// Saves anything secret under a name. An empty text removes it.
pub fn save_secret(name: &str, key: &str) -> Result<(), String> {
    let result = entry(name).and_then(|entry| write(&entry, key));
    #[cfg(target_os = "linux")]
    let result = match result {
        // If the store is locked instead, it can still hold an older key.
        Err(Error::PlatformFailure(_)) if !key.is_empty() => {
            log::error(
                "This desktop has no password store, so stream keys and accounts are lost when the computer \
                 restarts. Install GNOME Keyring or KWallet to keep them.",
            );
            until_restart(name).and_then(|entry| write(&entry, key))
        }
        Ok(()) | Err(Error::PlatformFailure(_)) => {
            until_restart(name).and_then(|entry| write(&entry, ""))
        }
        other => other,
    };
    // The details of the error could contain the key.
    result.map_err(|_: Error| {
        "The stream key or account could not be saved in the system's password store.".into()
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
fn until_restart(name: &str) -> Result<Entry, Error> {
    let credential = keyring::keyutils::KeyutilsCredential::new_with_target(
        None,
        "TwinFrame Studio, until restart",
        name,
    )?;
    Ok(Entry::new_with_credential(Box::new(credential)))
}

/// Which of these destinations have a key.
pub fn saved(destinations: &[u64]) -> BTreeSet<u64> {
    let mut saved = BTreeSet::new();
    for &destination in destinations {
        match read(&name(destination)) {
            Ok(_) => drop(saved.insert(destination)),
            // The user did not unlock the store. Do not ask for each key.
            Err(Error::NoStorageAccess(_)) => break,
            Err(_) => {}
        }
    }
    saved
}

pub fn load(destination: u64) -> Option<String> {
    load_secret(&name(destination))
}

pub fn load_secret(name: &str) -> Option<String> {
    read(name).ok()
}

fn read(name: &str) -> Result<String, Error> {
    let key = entry(name).and_then(|entry| entry.get_password());
    #[cfg(target_os = "linux")]
    let key = match key {
        Err(error) => until_restart(name)
            .and_then(|entry| entry.get_password())
            .map_err(|_| error),
        key => key,
    };
    key
}
