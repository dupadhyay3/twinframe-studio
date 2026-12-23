//! M0 prototype: a Qt Widgets window with a Qt Quick panel, a `libobs` preview
//! and OBS plugin docks, driven from Rust (PLG-00, PLG-02, PLG-10).

mod args;
mod bridge;

use std::{env, error::Error, path::PathBuf, process::ExitCode};

use obs::{Display, Obs, Scene, VideoSettings};
use obs_sys::obs_source_t;

use crate::{
    args::{Args, USAGE},
    bridge::{Handlers, QtApp},
};

const VIDEO: VideoSettings = VideoSettings {
    width: 1920,
    height: 1080,
    fps: 60,
};

fn main() -> ExitCode {
    let args = match Args::parse(env::args_os().skip(1)) {
        Ok(args) => args,
        Err(error) => {
            eprintln!("error: {error}\n\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: &Args) -> Result<(), Box<dyn Error>> {
    let folder = env::current_exe()?
        .parent()
        .ok_or("the app has no folder")?
        .to_path_buf();
    // On Windows, libobs looks for its modules relative to the working folder.
    if cfg!(windows) {
        env::set_current_dir(&folder)?;
    }

    let qt = QtApp::new();
    let core = Obs::startup("en-US", &settings_folder()?.join("plugin_config"))?;
    println!("libobs {}", core.version());
    core.reset_video(VIDEO)?;
    if !core.reset_audio() {
        return Err("audio could not start".into());
    }

    let window = qt
        .create_window(&folder.join("ui/Main.qml"))
        .ok_or("the interface did not load")?;
    if !core.load_core_modules() {
        return Err("a core module did not load".into());
    }
    if let Some(plugin) = &args.plugin {
        core.load_plugin(&plugin.binary, &plugin.data)?;
    }
    core.post_load_modules();
    let docks = window.dock_count();
    println!("plugin docks: {docks}");

    let scenes = [
        colour_scene(&core, "Scene 1", 0xFFDF_6C2D)?,
        colour_scene(&core, "Scene 2", 0xFF5C_A53C)?,
    ];
    let (width, height) = window.preview_size();
    // SAFETY: the preview belongs to `window`, which is dropped after `display`.
    let display = unsafe { Display::new(&core, window.preview(), width, height) }
        .ok_or("the preview could not start")?;

    let session = Session { scenes, display };
    window.run(&session, args.smoke_test_ms);

    core.clear_scene();
    drop(session);
    // Plugins may still use the window while they unload.
    drop(core);
    drop(window);

    if args.smoke_test_ms.is_some() && args.plugin.is_some() && docks == 0 {
        return Err("the plugin added no dock".into());
    }
    Ok(())
}

/// The folder for this user's settings on each platform.
fn settings_folder() -> Result<PathBuf, String> {
    let variable = |name| env::var_os(name).filter(|value| !value.is_empty());
    let parent = if cfg!(windows) {
        variable("APPDATA").map(PathBuf::from)
    } else {
        let home = variable("HOME").map(PathBuf::from);
        if cfg!(target_os = "macos") {
            home.map(|home| home.join("Library/Application Support"))
        } else {
            variable("XDG_CONFIG_HOME")
                .map(PathBuf::from)
                .or_else(|| home.map(|home| home.join(".config")))
        }
    };
    parent
        .map(|parent| parent.join("twinframe-studio"))
        .ok_or_else(|| "the user settings folder was not found".into())
}

fn colour_scene<'obs>(core: &'obs Obs, name: &str, colour: u32) -> Result<Scene<'obs>, String> {
    Scene::new(core, name)
        .filter(|scene| scene.add_colour(core, &format!("{name} colour"), colour))
        .ok_or_else(|| format!("{name} could not be created"))
}

struct Session<'obs> {
    scenes: [Scene<'obs>; 2],
    display: Display<'obs>,
}

impl Handlers for Session<'_> {
    fn select_scene(&self, index: usize) -> *mut obs_source_t {
        let scene = self.scenes.get(index).unwrap_or(&self.scenes[0]);
        scene.show();
        scene.source()
    }

    fn preview_resized(&self, width: u32, height: u32) {
        self.display.resize(width, height);
    }
}
