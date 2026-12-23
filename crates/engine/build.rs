//! Lets this crate's tests find the `libobs` build. Windows has no equivalent
//! and needs the library folder on `PATH`.

use std::env;

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    if env::var_os("CARGO_CFG_UNIX").is_some() {
        let dir = env::var("DEP_OBS_LIB_DIR").expect("set by obs-sys");
        println!("cargo::rustc-link-arg-tests=-Wl,-rpath,{dir}");
    }
}
