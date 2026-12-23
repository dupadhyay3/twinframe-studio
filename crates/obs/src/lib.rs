//! Safe wrapper around `libobs` (TEC-02, TEC-04).

mod context;
mod display;
mod module;
mod scene;
mod video;

pub use context::{Obs, StartupError, Version};
pub use display::{Display, NativeWindow};
pub use module::PluginError;
pub use scene::Scene;
pub use video::{VideoError, VideoSettings};
