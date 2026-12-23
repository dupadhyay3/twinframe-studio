//! Safe wrapper around `libobs` (TEC-02, TEC-04).

mod context;

pub use context::{Obs, StartupError, Version};
