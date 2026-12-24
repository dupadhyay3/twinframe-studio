use std::{
    fmt, fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize, de::DeserializeOwned};

use crate::{Collection, Preferences, Settings};

const FORMAT: u32 = 1;

/// Something kept in its own JSON file.
pub trait Stored: Serialize + DeserializeOwned + Default {
    /// Fixes small problems. Returns whether the value can be used.
    fn check(&mut self) -> bool;
}

impl Stored for Collection {
    fn check(&mut self) -> bool {
        self.repair()
    }
}

impl Stored for Settings {
    fn check(&mut self) -> bool {
        self.validate().is_ok()
    }
}

impl Stored for Preferences {
    fn check(&mut self) -> bool {
        true
    }
}

#[derive(Serialize, Deserialize)]
struct File<T> {
    format: u32,
    data: T,
}

/// Loads a file, or the default value if there is none yet.
///
/// A damaged file is an error, so that the caller does not overwrite it.
pub fn load<T: Stored>(path: &Path) -> Result<T, StoreError> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(T::default()),
        Err(error) => return Err(StoreError::Io(path.into(), error)),
    };
    let damaged = || StoreError::Damaged(path.into());
    let mut file: File<serde_json::Value> = serde_json::from_str(&text).map_err(|_| damaged())?;
    if file.format > FORMAT {
        return Err(StoreError::TooNew(path.into()));
    }
    let mut data: T = serde_json::from_value(file.data.take()).map_err(|_| damaged())?;
    if data.check() {
        Ok(data)
    } else {
        Err(damaged())
    }
}

/// The copy of a file from when it was last opened.
pub fn backup(path: &Path) -> PathBuf {
    path.with_extension("bak")
}

/// Loads a file as [`load`] does, and keeps a copy of a good one.
pub fn load_and_back_up<T: Stored>(path: &Path) -> Result<T, StoreError> {
    let data = load(path)?;
    if path.exists() {
        // Only the protection is missing without it.
        let _ = fs::copy(path, backup(path));
    }
    Ok(data)
}

/// The copy of a file that is damaged now, or `None` if there is no good one.
pub fn load_backup<T: Stored>(path: &Path) -> Option<T> {
    let copy = backup(path);
    copy.exists().then(|| load(&copy).ok()).flatten()
}

/// Saves a file. A crash or power cut leaves the old or the new version, never
/// a partial one.
pub fn save<T: Stored>(path: &Path, value: &T) -> Result<(), StoreError> {
    let write = || -> io::Result<()> {
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)?;
        }
        let temporary = path.with_extension("tmp");
        let mut file = fs::File::create(&temporary)?;
        let contents = File {
            format: FORMAT,
            data: value,
        };
        serde_json::to_writer_pretty(&mut file, &contents)?;
        file.flush()?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temporary, path)
    };
    write().map_err(|error| StoreError::Io(path.into(), error))
}

/// The file for a name that the user chose, or `None` if some system does not
/// allow it as a file name.
pub fn named_file(folder: &Path, name: &str) -> Option<PathBuf> {
    let forbidden = |c: char| c.is_control() || r#"/\:*?"<>|"#.contains(c);
    let usable = !name.is_empty()
        && name.len() <= 100
        && name.trim() == name
        && !name.starts_with('.')
        && !name.ends_with('.')
        && !name.contains(forbidden);
    usable.then(|| folder.join(format!("{name}.json")))
}

/// The names of the files in a folder, sorted.
pub fn file_names(folder: &Path) -> Vec<String> {
    let mut names: Vec<_> = fs::read_dir(folder)
        .into_iter()
        .flatten()
        .filter_map(|entry| {
            let path = entry.ok()?.path();
            let name = path.file_stem()?.to_str()?;
            (path.extension()? == "json").then(|| name.to_owned())
        })
        .collect();
    names.sort();
    names
}

#[derive(Debug)]
pub enum StoreError {
    Io(PathBuf, io::Error),
    Damaged(PathBuf),
    TooNew(PathBuf),
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(path, error) => write!(f, "{} could not be used: {error}", path.display()),
            Self::Damaged(path) => write!(f, "{} is damaged.", path.display()),
            Self::TooNew(path) => write!(
                f,
                "{} was saved by a newer version of TwinFrame Studio.",
                path.display()
            ),
        }
    }
}

impl std::error::Error for StoreError {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Layout, OutputMode};

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("twinframe-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        folder
    }

    #[test]
    fn names_are_safe_for_files() {
        let folder = Path::new("f");
        let file = named_file(folder, "Friday show").unwrap();
        assert_eq!(file, folder.join("Friday show.json"));
        for name in [
            "", "../up", "a/b", "a\\b", "C:", ".hidden", "end.", " space",
        ] {
            assert_eq!(named_file(folder, name), None, "{name}");
        }
    }

    #[test]
    fn both_layouts_survive_a_restart() {
        let folder = folder("scenes");
        let path = folder.join("scenes.json");
        let mut collection: Collection = load(&path).unwrap();
        assert_eq!(collection, Collection::default());

        let scene = collection.current().id;
        let mut settings = serde_json::Map::new();
        settings.insert("file".into(), "logo.png".into());
        let item = collection
            .add_source(scene, Layout::Vertical, "Logo", "image_source", settings)
            .unwrap();
        collection.link(scene, item).unwrap();
        save(&path, &collection).unwrap();
        assert_eq!(load::<Collection>(&path).unwrap(), collection);
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_damaged_file_comes_back_from_its_copy() {
        let folder = folder("backup");
        let path = folder.join("Show.json");
        load_and_back_up::<Settings>(&path).unwrap();
        assert_eq!(
            load_backup::<Settings>(&path),
            None,
            "a new one has no copy"
        );
        let settings = Settings {
            fps: 30,
            ..Settings::default()
        };
        save(&path, &settings).unwrap();
        load_and_back_up::<Settings>(&path).unwrap();
        fs::write(&path, "\0\0").unwrap();
        assert!(load_and_back_up::<Settings>(&path).is_err());
        assert_eq!(load_backup(&path), Some(settings));
        assert_eq!(file_names(&folder), ["Show"]);
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn unknown_and_damaged_files_are_errors() {
        let folder = folder("damaged");
        fs::create_dir_all(&folder).unwrap();
        let path = folder.join("settings.json");
        fs::write(&path, "{").unwrap();
        assert!(matches!(
            load::<Settings>(&path),
            Err(StoreError::Damaged(_))
        ));
        fs::write(&path, r#"{"format": 99, "data": {}}"#).unwrap();
        assert!(matches!(
            load::<Settings>(&path),
            Err(StoreError::TooNew(_))
        ));
        fs::write(&path, r#"{"format": 1, "data": {"mode": "both"}}"#).unwrap();
        let settings: Settings = load(&path).unwrap();
        assert_eq!(settings.mode, OutputMode::Both);
        assert_eq!(settings.fps, 60, "missing values use the default");
        fs::remove_dir_all(folder).unwrap();
    }
}
