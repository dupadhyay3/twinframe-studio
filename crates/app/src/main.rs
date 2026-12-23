//! The app: a Qt Widgets window that shows the QML of `ui/`, two `libobs`
//! previews and OBS plugin docks, driven from Rust (PLG-00, PLG-02, PLG-10).

mod app;
mod args;
mod bridge;
mod command;
mod keys;
mod saver;
mod session;
mod state;

use std::{env, error::Error, path::PathBuf, process::ExitCode};

use obs::{Display, Obs};
use twinframe_core::Layout;
use twinframe_engine::Engine;

use crate::{
    app::{App, Saved},
    args::{Args, USAGE},
    bridge::QtApp,
    session::Session,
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

    let user_folder = match &args.settings_folder {
        Some(folder) => folder.clone(),
        None => settings_folder()?,
    };

    let qt = QtApp::new();
    let core = Obs::startup("en-US", &user_folder.join("plugin_config"))?;
    println!("libobs {}", core.version());
    let saved = Saved::load(&user_folder);
    let engine = Engine::new(&core, &saved.settings)?;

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

    let mut app = App::new(engine, user_folder, saved);
    let display = |layout| {
        let (width, height) = window.preview_size(layout);
        let canvas = app.engine.canvas(layout);
        // SAFETY: the preview belongs to `window`, which outlives the app.
        unsafe { Display::new(canvas, window.preview(layout), width, height) }
            .ok_or("a preview could not start")
    };
    app.displays = Some([display(Layout::Horizontal)?, display(Layout::Vertical)?]);

    let session = Session::new(app, &window);
    session.publish();
    window.run(&session, args.smoke_test_ms);
    session.finish();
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
