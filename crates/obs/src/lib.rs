//! Safe wrapper around `libobs` (TEC-02, TEC-04).

mod canvas;
mod computer;
mod context;
mod data;
mod display;
mod encoder;
mod hotkey;
mod meter;
mod module;
mod output;
mod picture;
mod properties;
mod scene;
mod source;
mod stats;
mod video;

pub use canvas::{Canvas, Show};
pub use computer::{KeepAwake, free_disk_space, has_graphics_card};
pub use context::{Obs, StartupError, Version};
pub use data::Data;
pub use display::{Display, NativeWindow, Outline, Viewport, Zoom, fit};
pub use encoder::{AudioEncoder, VideoEncoder};
pub use hotkey::{Hotkey, KeyCombination, Modifiers};
pub use meter::Meter;
pub use module::PluginError;
pub use output::{Output, OutputEvent, StopReason};
pub use picture::{PendingPicture, Picture};
pub use properties::{Field, FieldKind, ListValue, PathKind, Properties, TextKind};
pub use scene::{FoundItem, Item, Placement, Scene, Transform};
pub use source::{Kind, Source};
pub use stats::{Cost, CpuMeter, memory_use};
pub use video::{Gpu, VideoError, VideoSettings};

use std::ffi::{CStr, CString, c_char};

/// The bits of C flags. The type of a C enum is signed on Windows only, so this
/// cast looks unnecessary elsewhere.
#[allow(clippy::unnecessary_cast)]
fn flag_bits(flags: obs_sys::obs_canvas_flags::Type) -> u32 {
    flags as u32
}

/// Text for `libobs`. Null characters cannot be passed on, so they are dropped.
fn c_text(text: &str) -> CString {
    CString::new(text.replace('\0', "")).expect("nulls were removed")
}

/// Copies text that `libobs` returned; null becomes empty.
///
/// # Safety
///
/// `text` must be null or a valid string.
unsafe fn from_c(text: *const c_char) -> String {
    if text.is_null() {
        return String::new();
    }
    // SAFETY: the caller guarantees a valid string.
    unsafe { CStr::from_ptr(text) }
        .to_string_lossy()
        .into_owned()
}
