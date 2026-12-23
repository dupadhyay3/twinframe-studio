//! The scene model and settings. Nothing here depends on `libobs` or Qt, so
//! all of it can be tested without a GPU.

mod collection;
mod history;
mod settings;
mod store;

pub use collection::{
    Collection, Crop, Group, Item, ItemId, Layout, ModelError, Move, Rect, Scene, SceneId, Source,
    SourceId,
};
pub use history::History;
pub use settings::{
    Destination, Encoder, OutputMode, OutputSettings, Service, Settings, SettingsError,
};
pub use store::{StoreError, load, save};
