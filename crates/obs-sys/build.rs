//! Generates the `libobs` bindings and links the library built from
//! `vendor/obs-studio`. The defaults match the build steps in `AGENTS.md`;
//! these variables override them:
//!
//! - `OBS_SOURCE_DIR`: OBS Studio source (default `vendor/obs-studio`)
//! - `OBS_BUILD_DIR`: OBS Studio build folder (default `build/obs`)
//! - `OBS_BUILD_CONFIG`: CMake configuration (default `RelWithDebInfo`)

use std::{
    env, fs,
    path::{Path, PathBuf},
};

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("crate is two folders below the workspace root")
        .to_path_buf();
    let source = dir_from_env("OBS_SOURCE_DIR", root.join("vendor/obs-studio"));
    let build = dir_from_env("OBS_BUILD_DIR", root.join("build/obs"));
    println!("cargo::rerun-if-env-changed=OBS_BUILD_CONFIG");
    let config = env::var("OBS_BUILD_CONFIG").unwrap_or_else(|_| "RelWithDebInfo".into());

    let header = source.join("libobs/obs.h");
    require(&header, "run scripts/fetch-obs.sh first");
    let config_dir = build.join("config");
    require(
        &config_dir.join("obsconfig.h"),
        "build libobs first, see AGENTS.md",
    );

    link(&source, &build, &config);
    generate(&source, &config_dir);
}

fn dir_from_env(name: &str, default: PathBuf) -> PathBuf {
    println!("cargo::rerun-if-env-changed={name}");
    env::var_os(name).map_or(default, PathBuf::from)
}

fn require(path: &Path, hint: &str) {
    assert!(path.exists(), "{} not found: {hint}", path.display());
    println!("cargo::rerun-if-changed={}", path.display());
}

/// Links `libobs`. Dependent crates get the folders that their tests need at run
/// time as `DEP_OBS_LIB_DIRS`.
fn link(source: &Path, build: &Path, config: &str) {
    let os = env::var("CARGO_CFG_TARGET_OS").expect("set by Cargo");
    let dir = match os.as_str() {
        // Xcode and Visual Studio add a folder per configuration; Ninja does not.
        "macos" | "windows" => build.join("libobs").join(config),
        _ => build.join("libobs"),
    };
    if os == "macos" {
        println!("cargo::rustc-link-search=framework={}", dir.display());
        println!("cargo::rustc-link-lib=framework=libobs");
    } else {
        println!("cargo::rustc-link-search=native={}", dir.display());
        println!("cargo::rustc-link-lib=dylib=obs");
    }
    let mut dirs = vec![dir];
    // The FFmpeg that `libobs` uses. On Linux it is a system library.
    dirs.extend(prebuilt(source, "lib"));
    let paths = env::join_paths(&dirs).expect("build folders have no separators");
    println!("cargo::metadata=lib_dirs={}", paths.display());
    if os != "windows" {
        for dir in dirs {
            println!("cargo::rustc-link-arg=-Wl,-rpath,{}", dir.display());
        }
    }
}

fn generate(source: &Path, config_dir: &Path) {
    let mut builder = bindgen::Builder::default()
        .header_contents(
            "bindings.h",
            "#include <obs.h>\n#include <util/bmem.h>\n#include <util/platform.h>\n#include <util/source-profiler.h>",
        )
        .clang_arg(format!("-I{}", source.join("libobs").display()))
        .clang_arg(format!("-I{}", config_dir.display()));
    if env::var("CARGO_CFG_TARGET_ENV").is_ok_and(|env| env == "msvc") {
        // An inline function in `util_uint64.h` uses `_udiv128`, which only the
        // Microsoft compiler knows. The bindings do not include it.
        builder = builder.clang_arg("-Wno-error=implicit-function-declaration");
        // The same for `MemoryBarrier` in SIMDe on ARM. Without this, SIMDe uses
        // C11 atomics there, but does not include their header.
        builder = builder.clang_arg("-D__STDC_NO_ATOMICS__=1");
    }
    // Headers such as SIMDe.
    for dir in prebuilt(source, "include") {
        builder = builder.clang_arg(format!("-I{}", dir.display()));
    }
    builder
        .allowlist_function("obs_.*|bnum_allocs|bfree|calldata_set_data")
        .allowlist_function("gs_(viewport|projection)_(push|pop)|gs_ortho|gs_set_viewport|gs_matrix_.*3?f?|gs_effect_.*|gs_draw_sprite|gs_enum_adapters")
        .allowlist_function("gs_texrender_.*|gs_stage.*|gs_clear|gs_blend_.*")
        .allowlist_function(
            "signal_handler_(dis)?connect|calldata_get_data|proc_handler_call|video_output_get_.*",
        )
        .allowlist_function(
            "source_profiler_.*|os_generate_formatted_filename|os_cpu_usage_info_.*|os_get_proc_resident_size|os_inhibit_sleep_.*|os_get_free_disk_space",
        )
        .allowlist_type("obs_.*")
        .allowlist_var("OBS_.*|GS_CLEAR_COLOR|LIBOBS_.*|MODULE_.*|MAX_AUDIO_CHANNELS")
        .default_enum_style(bindgen::EnumVariation::ModuleConsts)
        .parse_callbacks(Box::new(bindgen::CargoCallbacks::new()))
        .generate()
        .expect("bindings for obs.h")
        .write_to_file(PathBuf::from(env::var_os("OUT_DIR").expect("set by Cargo")).join("obs.rs"))
        .expect("write bindings");
}

/// A folder of the libraries that the OBS build downloads on Windows and macOS.
fn prebuilt(source: &Path, folder: &str) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(source.join(".deps")) else {
        return Vec::new();
    };
    entries
        .filter_map(|entry| Some(entry.ok()?.path()))
        // The others are Qt and Chromium.
        .filter(|path| path.join("include/simde").is_dir())
        .map(|path| path.join(folder))
        .collect()
}
