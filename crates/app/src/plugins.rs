//! Finds and loads the plugins that are installed for OBS Studio (PLG-03 to
//! PLG-05, PLG-13).

use std::{
    collections::BTreeMap,
    env, fs,
    path::{Path, PathBuf},
};

use obs::{Obs, PluginError};
use serde_json::{Value, json};
use twinframe_core::Preferences;

use crate::{app::config_folder, log};

/// Holds the name of the plugin that loads now. It only survives a crash.
const LOADING: &str = "loading-plugin.txt";

/// Parts of OBS Studio in its old plugin folder. The app has its own, or cannot
/// use them.
const PARTS_OF_OBS: [&str; 33] = [
    "aja",
    "aja-output-ui",
    "chrome_elf",
    "coreaudio-encoder",
    "decklink",
    "decklink-captions",
    "decklink-output-ui",
    "enc-amf",
    "frontend-tools",
    "image-source",
    "libcef",
    "libegl",
    "libglesv2",
    "nv-filters",
    "obs-browser",
    "obs-ffmpeg",
    "obs-filters",
    "obs-nvenc",
    "obs-outputs",
    "obs-qsv11",
    "obs-text",
    "obs-transitions",
    "obs-vst",
    "obs-webrtc",
    "obs-websocket",
    "obs-x264",
    "rtmp-services",
    "text-freetype2",
    "vlc-video",
    "vulkan-1",
    "win-capture",
    "win-dshow",
    "win-wasapi",
];

#[derive(Debug, PartialEq, Eq)]
pub struct Plugin {
    pub name: String,
    file: PathBuf,
    data: PathBuf,
}

#[derive(Debug, Default)]
pub struct Plugins {
    list: Vec<(Plugin, State)>,
    /// The plugin that was turned off, because the app closed while it loaded.
    pub crashed: Option<String>,
}

#[derive(Debug, PartialEq, Eq)]
enum State {
    Loaded,
    Off,
    Failed(String),
}

impl Plugins {
    /// Loads every plugin that is not turned off. `folder` is for the settings of
    /// the app.
    pub fn load(core: &Obs, folder: &Path, preferences: &mut Preferences, safe_mode: bool) -> Self {
        let marker = folder.join(LOADING);
        let crashed = fs::read_to_string(&marker).ok();
        if let Some(name) = &crashed {
            preferences.plugins_off.insert(name.clone());
            let _ = fs::remove_file(&marker);
        }
        let mut list = Vec::new();
        for plugin in find_all() {
            let state = if safe_mode || preferences.plugins_off.contains(&plugin.name) {
                State::Off
            } else {
                // Without the file, only the protection from a crash is missing.
                let _ = fs::write(&marker, &plugin.name);
                match core.load_plugin(&plugin.file, &plugin.data) {
                    Ok(()) => State::Loaded,
                    // A library that a plugin needs, or a tool.
                    Err(error) if error == PluginError::NOT_A_PLUGIN => continue,
                    Err(error) => State::Failed(error.to_string()),
                }
            };
            log::info(&format!("plugin {}: {state:?}", plugin.name));
            list.push((plugin, state));
        }
        let _ = fs::remove_file(&marker);
        Self { list, crashed }
    }

    pub fn state(&self, preferences: &Preferences) -> Value {
        let row = |(plugin, state): &(Plugin, State)| {
            json!({
                "name": plugin.name,
                "file": plugin.file,
                "isLoaded": *state == State::Loaded,
                "problem": match state {
                    State::Failed(problem) => Some(problem),
                    _ => None,
                },
                // For the next start.
                "on": !preferences.plugins_off.contains(&plugin.name),
            })
        };
        json!(self.list.iter().map(row).collect::<Vec<_>>())
    }
}

/// Where new plugins belong.
pub fn folder() -> Option<PathBuf> {
    let root = if cfg!(windows) {
        env::var_os("ProgramData")?.into()
    } else {
        config_folder()?
    };
    Some(root.join("obs-studio/plugins"))
}

fn find_all() -> Vec<Plugin> {
    let mut found = BTreeMap::new();
    if let Some(folder) = folder() {
        for path in entries(&folder) {
            add(&mut found, in_folder(&path));
        }
    }
    // Older plugins are inside the folder of OBS Studio.
    if cfg!(windows)
        && let Some(programs) = env::var_os("ProgramFiles")
    {
        let obs = Path::new(&programs).join("obs-studio");
        for path in entries(&obs.join("obs-plugins/64bit")) {
            add(&mut found, in_obs(&path, &obs.join("data/obs-plugins")));
        }
    }
    found.into_values().collect()
}

/// The first place wins, as in OBS.
fn add(found: &mut BTreeMap<String, Plugin>, plugin: Option<Plugin>) {
    if let Some(plugin) = plugin {
        found.entry(plugin.name.clone()).or_insert(plugin);
    }
}

fn entries(folder: &Path) -> Vec<PathBuf> {
    let entries = fs::read_dir(folder).into_iter().flatten();
    entries
        .filter_map(|entry| Some(entry.ok()?.path()))
        .collect()
}

/// A plugin with a folder of its own, in the layout of OBS 33 or the older one.
fn in_folder(folder: &Path) -> Option<Plugin> {
    let (name, places) = if cfg!(target_os = "macos") {
        let name = folder.file_name()?.to_str()?.strip_suffix(".plugin")?;
        (
            name,
            vec![(format!("Contents/MacOS/{name}"), "Contents/Resources")],
        )
    } else {
        let name = folder.file_name()?.to_str()?;
        let file = format!("{name}.{}", env::consts::DLL_EXTENSION);
        (
            name,
            vec![
                (file.clone(), "data"),
                (format!("bin/64bit/{file}"), "data"),
            ],
        )
    };
    let (file, data) = places
        .into_iter()
        .find(|(file, _)| folder.join(file).is_file())?;
    Some(Plugin {
        name: name.into(),
        file: folder.join(file),
        data: folder.join(data),
    })
}

/// A plugin beside those of OBS itself.
fn in_obs(file: &Path, data: &Path) -> Option<Plugin> {
    let name = file.file_stem()?.to_str()?;
    let is_library = file.extension().is_some_and(|extension| extension == "dll");
    if !is_library || PARTS_OF_OBS.contains(&name.to_lowercase().as_str()) {
        return None;
    }
    Some(Plugin {
        name: name.into(),
        file: file.into(),
        data: data.join(name),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn finds_both_folder_layouts() {
        let root = env::temp_dir().join(format!("twinframe-plugins-{}", std::process::id()));
        let file = |name: &str| format!("{name}.{}", env::consts::DLL_EXTENSION);
        fs::create_dir_all(root.join("new")).unwrap();
        fs::create_dir_all(root.join("old/bin/64bit")).unwrap();
        fs::create_dir_all(root.join("empty")).unwrap();
        fs::write(root.join("new").join(file("new")), "").unwrap();
        fs::write(root.join("old/bin/64bit").join(file("old")), "").unwrap();
        let mut found = BTreeMap::new();
        for path in entries(&root) {
            add(&mut found, in_folder(&path));
        }
        fs::remove_dir_all(&root).unwrap();
        assert_eq!(found.keys().collect::<Vec<_>>(), ["new", "old"]);
        assert_eq!(found["old"].data, root.join("old/data"));
    }

    #[test]
    fn leaves_out_the_parts_of_obs() {
        let find = |file| in_obs(Path::new(file), Path::new("data"));
        assert_eq!(find("64bit/win-capture.dll"), None);
        assert_eq!(find("64bit/libEGL.dll"), None);
        assert_eq!(find("64bit/readme.txt"), None);
        let plugin = find("64bit/move-transition.dll").unwrap();
        assert_eq!(plugin.data, Path::new("data/move-transition"));
    }
}
