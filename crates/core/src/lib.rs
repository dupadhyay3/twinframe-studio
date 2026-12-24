//! The scene model and settings. Nothing here depends on `libobs` or Qt, so
//! all of it can be tested without a GPU.

mod collection;
mod edit;
mod history;
mod import;
mod import_profile;
mod page;
mod performance;
mod platform;
mod settings;
mod shortcut;
mod store;
mod version;

pub use collection::{
    Bundle, Collection, CopiedItem, Crop, Filter, FilterId, Flip, Group, Item, ItemId, Layout,
    ModelError, Move, Place, Rect, Role, Scene, SceneId, Seen, Source, SourceId, Transition,
};
pub use edit::{Grab, ItemBox, Point, crop_to_fill, fills, picture_rect};
pub use history::History;
pub use import::{Import, ImportError, Unplaced, aligned, flipped_align, import_obs};
pub use import_profile::{ProfileImport, import_obs_profile};
pub use page::WebPage;
pub use performance::{FrameWatch, lost_share};
pub use platform::{Category, Platform, Privacy, StreamDetails};
pub use settings::{
    Codec, Destination, Encoder, Look, OutputMode, OutputSettings, Panels, Preferences, Protocol,
    RecordingQuality, Service, Settings, SettingsError, Theme,
};
pub use shortcut::{AppAction, Shortcut, SoundAction};
pub use store::{
    StoreError, Stored, backup, file_names, load, load_and_back_up, load_backup, named_file, save,
};
pub use version::is_newer;
