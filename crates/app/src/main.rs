//! The app: a Qt Widgets window that shows the QML of `ui/`, two `libobs`
//! previews and OBS plugin docks, driven from Rust (PLG-00, PLG-02, PLG-10).

// No console window for the installed app.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod accounts;
mod app;
mod args;
mod benchmark;
mod bridge;
mod command;
mod disk;
mod hardware_test;
mod hotkeys;
mod keys;
mod levels;
mod log;
mod plugins;
mod running;
mod saver;
mod session;
mod state;

use std::{
    env,
    error::Error,
    path::{Path, PathBuf},
    process::ExitCode,
};

use obs::{Display, Obs};
use twinframe_core::Layout;
use twinframe_engine::Engine;
use twinframe_platforms::Servers;

use crate::{
    app::{App, Saved, config_folder},
    args::{Args, USAGE},
    bridge::QtApp,
    plugins::Plugins,
    running::Running,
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
            log::error(&error.to_string());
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
        None => config_folder()
            .ok_or("the user settings folder was not found")?
            .join("twinframe-studio"),
    };

    let Ok(running) = Running::start(&user_folder) else {
        let error = "TwinFrame Studio is already running.";
        if args.smoke_test_ms.is_none() {
            QtApp::new().show_error(error);
        }
        return Err(error.into());
    };
    // Without a log file the messages still go to the terminal.
    let log_folder = user_folder.join("logs");
    let last_log = log::last(&log_folder).filter(|_| running.crashed_before);
    let log_file = log::open(&log_folder).ok();
    log::catch_panics();

    let qt = QtApp::new();
    let result = start(args, &qt, &folder, user_folder, log_file, last_log);
    // Nobody can close the message of a test.
    if let Err(error) = &result
        && args.smoke_test_ms.is_none()
    {
        qt.show_error(&format!(
            "TwinFrame Studio could not start: {error}.\n\nThe log is in {}.",
            log_folder.display()
        ));
    }
    result
}

fn start(
    args: &Args,
    qt: &QtApp,
    folder: &Path,
    user_folder: PathBuf,
    log_file: Option<PathBuf>,
    // Of a run that crashed.
    last_log: Option<PathBuf>,
) -> Result<(), Box<dyn Error>> {
    let core = Obs::startup("en-US", &user_folder.join("plugin_config"))?;
    log::info(&format!(
        "TwinFrame Studio {}, libobs {}",
        env!("CARGO_PKG_VERSION"),
        core.version()
    ));
    if obs::has_graphics_card() {
        core.allow_browser_gpu();
    }
    #[cfg(target_os = "macos")]
    core.set_program_name(c"twinframe-studio");
    let mut saved = Saved::load(&user_folder);
    if let Some(log) = last_log {
        saved.problem.get_or_insert_with(|| {
            format!(
                "TwinFrame Studio did not close properly last time. If this happens again, turn \
                 on safe mode in Settings, App, Plugins. The reason can be in {}.",
                log.display()
            )
        });
    }
    let gpu = saved.preferences.gpu;
    let engine = Engine::new(&core, &saved.settings, gpu).or_else(|error| {
        if gpu == 0 {
            return Err(error);
        }
        // The chosen graphics card can be gone.
        log::error(&format!("graphics card {gpu}: {error}"));
        saved.preferences.gpu = 0;
        Engine::new(&core, &saved.settings, 0)
    })?;

    let safe_mode = args.safe_mode || saved.preferences.safe_mode;
    let window = qt
        .create_window(
            &folder.join("ui/Main.qml"),
            safe_mode,
            &user_folder.join(app::PLUGIN_SETTINGS),
            &saved.preferences.profile,
        )
        .ok_or("the interface did not load")?;
    if !core.load_core_modules() {
        return Err("a core module did not load".into());
    }
    if let Some(plugin) = &args.plugin {
        core.load_plugin(&plugin.binary, &plugin.data)?;
    }
    let plugins = Plugins::load(&core, &user_folder, &mut saved.preferences, safe_mode);
    core.post_load_modules();
    let docks = window.dock_count();
    log::info(&format!("plugin docks: {docks}"));

    // Before their places are restored.
    window.set_pages(&saved.preferences.pages);
    window.restore(&saved.preferences.window);

    // Scripts can add kinds of sources that the scenes use.
    window.load_plugin_data(&saved.model.plugin_data);
    let mut app = App::new(engine, user_folder, log_file, saved, plugins);
    app.has_browser = window.has_browser();
    if let Some(address) = &args.platform_server {
        let servers = Servers::stand_in(address);
        app.accounts.servers = servers.ok_or("--platform-server needs http://127.0.0.1:PORT")?;
    }
    let display = |layout| {
        let (width, height) = window.preview_size(layout);
        let canvas = app.engine.canvas(layout);
        // SAFETY: the preview belongs to `window`, which outlives the app.
        unsafe { Display::new(canvas, window.preview(layout), width, height) }
            .ok_or("a preview could not start")
    };
    let displays = [display(Layout::Horizontal)?, display(Layout::Vertical)?];
    app.show_in(displays);

    if args.record {
        app.record_both()?;
    }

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
