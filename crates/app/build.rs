//! Links the Qt bridge that `scripts/build-app.sh` builds in `build/bridge`.

use std::{env, path::Path};

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("crate is two folders below the workspace root");
    let mut dir = root.join("build/bridge");
    let os = env::var("CARGO_CFG_TARGET_OS").expect("set by Cargo");
    if os == "windows" {
        let resources = dir.join("app.res");
        println!("cargo::rerun-if-changed={}", resources.display());
        println!("cargo::rustc-link-arg-bins={}", resources.display());
        dir.push("RelWithDebInfo");
    }
    assert!(
        dir.exists(),
        "{} not found: run scripts/build-app.sh",
        dir.display()
    );
    println!("cargo::rustc-link-search=native={}", dir.display());
    println!("cargo::rustc-link-lib=dylib=twinframe-bridge");
    // The unit tests run from Cargo's folder.
    if os != "windows" && env::var("PROFILE").is_ok_and(|profile| profile == "debug") {
        for dir in [dir, root.join("build/obs/libobs")] {
            println!("cargo::rustc-link-arg-bins=-Wl,-rpath,{}", dir.display());
        }
    }
    match os.as_str() {
        "linux" => println!("cargo::rustc-link-arg-bins=-Wl,-rpath,$ORIGIN/../lib"),
        "macos" => {
            println!("cargo::rustc-link-arg-bins=-Wl,-rpath,@executable_path/../Frameworks");
        }
        _ => {}
    }
}
