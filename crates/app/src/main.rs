//! M0 prototype: a Qt Widgets window with a Qt Quick panel, a `libobs` preview
//! and OBS plugin docks, driven from Rust (PLG-00, PLG-02, PLG-10).

mod args;
mod bridge;

use std::{cell::RefCell, env, error::Error, path::PathBuf, process::ExitCode, ptr};

use obs::{Display, Obs};
use obs_sys::obs_source_t;
use serde_json::json;
use twinframe_core::{Collection, Layout, SceneId, Settings};
use twinframe_engine::Engine;

use crate::{
    args::{Args, USAGE},
    bridge::{Handlers, QtApp},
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
    let mut engine = Engine::new(&core, &Settings::default())?;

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

    let mut model = Collection::default();
    let scenes = [
        model.current().id,
        model.add_scene("Scene 2").expect("a valid name"),
    ];
    for (scene, colour) in scenes.into_iter().zip([0xFFDF_6C2D_u32, 0xFF5C_A53C]) {
        add_colour(&mut model, scene, colour);
    }
    engine.apply(&model);

    let (width, height) = window.preview_size();
    let canvas = engine.canvas(Layout::Horizontal);
    // SAFETY: the preview belongs to `window`, which is dropped after `display`.
    let display = unsafe { Display::new(canvas, window.preview(), width, height) }
        .ok_or("the preview could not start")?;

    let session = Session {
        display,
        scenes,
        state: RefCell::new((model, engine)),
    };
    window.run(&session, args.smoke_test_ms);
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

fn add_colour(model: &mut Collection, scene: SceneId, colour: u32) {
    let settings = json!({"color": colour, "width": 1920, "height": 1080});
    let settings = settings.as_object().cloned().unwrap_or_default();
    model
        .add_source(
            scene,
            Layout::Horizontal,
            "Colour",
            "color_source_v3",
            settings,
        )
        .expect("the scene exists");
}

struct Session {
    display: Display,
    scenes: [SceneId; 2],
    state: RefCell<(Collection, Engine)>,
}

impl Handlers for Session {
    fn select_scene(&self, index: usize) -> *mut obs_source_t {
        let id = self.scenes[index.min(1)];
        let (model, engine) = &mut *self.state.borrow_mut();
        if model.select(id).is_ok() {
            engine.apply(model);
        }
        engine
            .scene(id, Layout::Horizontal)
            .map_or(ptr::null_mut(), |scene| scene.source())
    }

    fn preview_resized(&self, width: u32, height: u32) {
        self.display.resize(width, height);
    }
}
