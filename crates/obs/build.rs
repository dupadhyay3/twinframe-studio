//! Lets this crate's tests find the `libobs` build. Windows has no equivalent
//! and needs the library folder on `PATH`.

use std::env;

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    if env::var_os("CARGO_CFG_UNIX").is_some() {
        let dirs = env::var_os("DEP_OBS_LIB_DIRS").expect("set by obs-sys");
        for dir in env::split_paths(&dirs) {
            // `rustc-link-arg-tests` would leave out the tests inside `src`.
            println!("cargo::rustc-link-arg=-Wl,-rpath,{}", dir.display());
        }
    }
}
