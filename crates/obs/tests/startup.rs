//! `libobs` has one global core per process, so this file holds one test.

use std::{ffi::c_long, path::Path};

use obs::{Obs, StartupError};

#[test]
fn starts_and_shuts_down() {
    // No module is loaded, so nothing is written here.
    let config = Path::new(env!("CARGO_TARGET_TMPDIR"));

    assert_eq!(
        Obs::startup("en\0US", config).unwrap_err(),
        StartupError::InvalidLocale
    );

    let core = Obs::startup("en-US", config).expect("first start");
    let version = core.version();
    assert_eq!((version.major, version.minor), (33, 0), "pinned release");
    assert_eq!(
        Obs::startup("en-US", config).unwrap_err(),
        StartupError::Failed,
        "only one core can run"
    );
    drop(core);

    let before = allocations();
    let core = Obs::startup("en-US", config).expect("restart after shutdown");
    let scene = core.main_canvas().new_scene("Scene").expect("scene");
    drop(scene);
    drop(core);
    assert_eq!(allocations(), before, "everything is released");
}

/// The number of blocks that `libobs` has allocated and not freed.
fn allocations() -> c_long {
    // SAFETY: this only reads a counter.
    unsafe { obs_sys::bnum_allocs() }
}
