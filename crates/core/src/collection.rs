mod merge;

use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
    ops::Range,
};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::{
    Shortcut, SoundAction,
    edit::{covers, crop_to_fill, picture_rect},
};

/// One of the two layouts of a scene.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Layout {
    Horizontal,
    Vertical,
}

impl Layout {
    pub const ALL: [Self; 2] = [Self::Horizontal, Self::Vertical];

    pub fn other(self) -> Self {
        match self {
            Self::Horizontal => Self::Vertical,
            Self::Vertical => Self::Horizontal,
        }
    }

    /// The size that item positions refer to. Outputs scale from it.
    pub fn canvas_size(self) -> (u32, u32) {
        match self {
            Self::Horizontal => (1920, 1080),
            Self::Vertical => (1080, 1920),
        }
    }
}

macro_rules! id {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $name(pub u64);
    };
}

id!(
    /// Identifies a scene in its collection.
    SceneId
);
id!(
    /// Identifies a source. A source used by both layouts is linked.
    SourceId
);
id!(
    /// Identifies one use of a source in a layout, or a bundle of them.
    ItemId
);
id!(
    /// Identifies a filter of a source.
    FilterId
);

/// A rectangle in canvas pixels.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Rect {
    /// The smallest side that an item can have, so that it stays selectable.
    pub const MIN_SIDE: f32 = 16.0;

    /// The whole canvas of a layout.
    pub fn full(layout: Layout) -> Self {
        let (width, height) = layout.canvas_size();
        Self {
            x: 0.0,
            y: 0.0,
            width: width as f32,
            height: height as f32,
        }
    }

    /// At the bottom right, for a small wide picture over the rest.
    pub fn corner(layout: Layout) -> Self {
        let full = Self::full(layout);
        let width = match layout {
            Layout::Horizontal => full.width / 4.0,
            Layout::Vertical => full.width / 2.0,
        };
        let height = width * 9.0 / 16.0;
        let margin = width / 12.0;
        Self {
            x: full.width - width - margin,
            y: full.height - height - margin,
            width,
            height,
        }
    }

    fn is_valid(self) -> bool {
        [self.x, self.y, self.width, self.height]
            .iter()
            .all(|value| value.is_finite())
            && self.width >= Self::MIN_SIDE
            && self.height >= Self::MIN_SIDE
    }
}

/// What [`Collection::create_vertical`] must know about an item.
#[derive(Debug, Clone, Copy)]
pub struct Seen {
    /// The size of its picture in each layout, or zero while it has none.
    pub sizes: [(u32, u32); 2],
    pub role: Role,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Still,
    Camera,
    /// A web page, which is often transparent.
    Page,
    Other,
}

/// What becomes of an item in the vertical layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Part {
    Behind,
    Stacked,
    Over,
    Small,
}

/// The largest part of the canvas that counts as a small picture.
const SMALL: f32 = 0.2;

/// The place of a small horizontal picture in the vertical layout: around the same
/// point, and never outside.
fn small_rect(picture: Rect) -> Rect {
    let from = Rect::full(Layout::Horizontal);
    let to = Rect::full(Layout::Vertical);
    let scale = (to.width * 0.9 / picture.width).min(1.0);
    let (width, height) = (picture.width * scale, picture.height * scale);
    let place = |start: f32, size: f32, from: f32, to: f32, new: f32| {
        ((start + size / 2.0) / from * to - new / 2.0).clamp(0.0, (to - new).max(0.0))
    };
    Rect {
        x: place(picture.x, picture.width, from.width, to.width, width),
        y: place(picture.y, picture.height, from.height, to.height, height),
        width,
        height,
    }
}

/// Source pixels to cut from each side.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Crop {
    pub left: u32,
    pub top: u32,
    pub right: u32,
    pub bottom: u32,
}

/// Mirrors a picture inside its box.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Flip {
    /// Changes left and right.
    pub across: bool,
    /// Changes top and bottom.
    pub down: bool,
}

/// A camera, image or other input. Settings belong to the source, so linked
/// items share them; placement belongs to the [`Item`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Source {
    pub name: String,
    /// The `libobs` source type, such as `image_source`.
    pub kind: String,
    /// Another scene of the collection, instead of a `libobs` source (SRC-06).
    /// Each layout shows the same layout of that scene.
    #[serde(default)]
    pub scene: Option<SceneId>,
    #[serde(default)]
    pub settings: Map<String, Value>,
    /// Linear volume, where 1.0 is unchanged.
    #[serde(default = "full_volume")]
    pub volume: f32,
    #[serde(default)]
    pub muted: bool,
    /// From first to last.
    #[serde(default)]
    pub filters: Vec<Filter>,
    /// Delays the sound, or plays it earlier if negative (AUD-04).
    #[serde(default)]
    pub sync_offset_ms: i32,
    /// Whether the user hears it too (AUD-04).
    #[serde(default)]
    pub monitored: bool,
    /// The audio tracks with this sound, one bit each (AUD-05). Streams and
    /// players use the first; recordings also keep the others.
    #[serde(default = "first_track")]
    pub tracks: u8,
    #[serde(default)]
    pub hotkeys: BTreeMap<SoundAction, Shortcut>,
}

impl Source {
    /// Whether both take the same sound, from the same microphone for example.
    /// Then it is heard twice (AUD-10).
    pub fn is_same_input(&self, other: &Self) -> bool {
        let device = |source: &Self| {
            let device = source.settings.get("device_id")?.as_str()?;
            (device != "default").then(|| device.to_owned())
        };
        let has_device =
            |source: &Self| source.settings.is_empty() || source.settings.contains_key("device_id");
        self.kind == other.kind
            && (self.settings == other.settings
                || has_device(self) && has_device(other) && device(self) == device(other))
    }

    pub const TRACKS: u32 = 6;
    /// The `kind` of a source that shows a scene.
    pub const SCENE: &'static str = "scene";
}

/// Changes the picture or sound of a source (VID-02, AUD-03).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Filter {
    pub id: FilterId,
    pub name: String,
    /// The `libobs` filter type.
    pub kind: String,
    #[serde(default)]
    pub settings: Map<String, Value>,
    pub enabled: bool,
}

/// How one scene becomes the next (VID-03).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Transition {
    /// The `libobs` transition type, or `CUT`.
    pub kind: String,
    pub duration_ms: u32,
    #[serde(default)]
    pub settings: Map<String, Value>,
}

impl Transition {
    /// Shows the next scene at once.
    pub const CUT: &'static str = "cut_transition";

    fn checked(self) -> Result<Self, ModelError> {
        if (50..=20_000).contains(&self.duration_ms) {
            Ok(self)
        } else {
            Err(ModelError::InvalidValue)
        }
    }
}

impl Default for Transition {
    fn default() -> Self {
        Self {
            kind: "fade_transition".into(),
            duration_ms: 300,
            settings: Map::new(),
        }
    }
}

fn first_track() -> u8 {
    1
}

fn full_volume() -> f32 {
    1.0
}

/// One use of a source in a layout.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Item {
    pub id: ItemId,
    pub source: SourceId,
    pub rect: Rect,
    #[serde(default)]
    pub crop: Crop,
    /// Degrees clockwise.
    #[serde(default)]
    pub rotation: f32,
    #[serde(default)]
    pub flip: Flip,
    pub visible: bool,
    pub locked: bool,
    /// The [`Bundle`] that it is part of.
    #[serde(default)]
    pub bundle: Option<ItemId>,
    /// How it appears and vanishes when it is shown or hidden; `None` is at
    /// once (SRC-12).
    #[serde(default)]
    pub appear: Option<Transition>,
    #[serde(default)]
    pub vanish: Option<Transition>,
}

impl Item {
    pub fn place(&self) -> Place {
        Place {
            rect: self.rect,
            crop: self.crop,
            rotation: self.rotation,
            flip: self.flip,
        }
    }

    fn set_place(&mut self, place: &Place) {
        self.rect = place.rect;
        self.crop = place.crop;
        self.rotation = place.rotation;
        self.flip = place.flip;
    }
}

/// Everything about where and how an item is drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    pub rect: Rect,
    pub crop: Crop,
    pub rotation: f32,
    pub flip: Flip,
}

impl Place {
    pub fn is_valid(&self) -> bool {
        self.rect.is_valid() && self.rotation.is_finite()
    }

    /// As large as the layout, for a picture of `size` source pixels: it covers
    /// all of it and loses what does not fit, or it is whole.
    pub fn enlarged(self, layout: Layout, size: (u32, u32), covers: bool) -> Self {
        let mut rect = Rect::full(layout);
        // On its side, the box is turned around the same middle.
        let turns = (self.rotation / 90.0).round();
        if (self.rotation - turns * 90.0).abs() < 0.01 && turns.rem_euclid(2.0) == 1.0 {
            rect = Rect {
                x: (rect.width - rect.height) / 2.0,
                y: (rect.height - rect.width) / 2.0,
                width: rect.height,
                height: rect.width,
            };
        }
        let crop = if covers {
            crop_to_fill(size, self.crop, rect)
        } else {
            Crop::default()
        };
        Self { rect, crop, ..self }
    }
}

/// Items of one layout that the user handles as one (SRC-06, EDT-05). The user
/// calls this a group. Its items are next to each other in the drawing order,
/// and it has at least one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bundle {
    pub id: ItemId,
    pub name: String,
    /// Hides all its items if false.
    pub visible: bool,
    pub locked: bool,
}

/// The sources of one layout, from back to front.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Group {
    pub items: Vec<Item>,
    #[serde(default)]
    pub bundles: Vec<Bundle>,
}

impl Group {
    pub fn bundle(&self, id: ItemId) -> Option<&Bundle> {
        self.bundles.iter().find(|bundle| bundle.id == id)
    }

    pub fn members(&self, bundle: ItemId) -> impl Iterator<Item = &Item> {
        let items = self.items.iter();
        items.filter(move |item| item.bundle == Some(bundle))
    }

    fn bundle_of(&self, item: &Item) -> Option<&Bundle> {
        self.bundle(item.bundle?)
    }

    /// Whether neither the item nor its bundle is hidden.
    pub fn is_shown(&self, item: &Item) -> bool {
        item.visible && self.bundle_of(item).is_none_or(|bundle| bundle.visible)
    }

    /// Whether the item or its bundle is locked.
    pub fn is_locked(&self, item: &Item) -> bool {
        item.locked || self.bundle_of(item).is_some_and(|bundle| bundle.locked)
    }

    /// Where an item or a bundle is in the drawing order.
    fn range(&self, id: ItemId) -> Option<Range<usize>> {
        let is_part = |item: &Item| item.id == id || item.bundle == Some(id);
        let start = self.items.iter().position(is_part)?;
        let length = self.items[start..].iter().take_while(|i| is_part(i));
        Some(start..start + length.count())
    }

    /// Like [`Self::range`] for whatever is at an index: its bundle, or itself.
    fn range_at(&self, index: usize) -> Range<usize> {
        let item = &self.items[index];
        self.range(item.bundle.unwrap_or(item.id))
            .expect("the item is in the list")
    }

    /// Forgets bundles without items, and puts the items of the others together.
    fn tidy(&mut self) {
        let items = &mut self.items;
        self.bundles
            .retain(|bundle| items.iter().any(|item| item.bundle == Some(bundle.id)));
        for item in items.iter_mut() {
            let bundles = &self.bundles;
            item.bundle = item.bundle.filter(|id| bundles.iter().any(|b| b.id == *id));
        }
        for bundle in &self.bundles {
            let is_part = |item: &Item| item.bundle == Some(bundle.id);
            let start = items.iter().position(is_part).unwrap_or(0);
            // Stable, so everything else keeps its order.
            items[start..].sort_by_key(|item| !is_part(item));
        }
    }
}

/// One entry of the scene list, with a layout for each orientation (ORI-02).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Scene {
    pub id: SceneId,
    pub name: String,
    pub horizontal: Group,
    pub vertical: Group,
    /// Shows the scene (UX-02).
    #[serde(default)]
    pub hotkey: Option<Shortcut>,
    /// How this scene appears, instead of like the others (VID-10).
    #[serde(default)]
    pub transition: Option<Transition>,
}

impl Scene {
    pub fn group(&self, layout: Layout) -> &Group {
        match layout {
            Layout::Horizontal => &self.horizontal,
            Layout::Vertical => &self.vertical,
        }
    }

    fn group_mut(&mut self, layout: Layout) -> &mut Group {
        match layout {
            Layout::Horizontal => &mut self.horizontal,
            Layout::Vertical => &mut self.vertical,
        }
    }

    /// Whether both layouts use this source (EDT-11).
    pub fn is_linked(&self, source: SourceId) -> bool {
        Layout::ALL
            .iter()
            .all(|&layout| self.group(layout).items.iter().any(|i| i.source == source))
    }
}

/// A source that the user copied, and how a layout shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct CopiedItem {
    item: Item,
    layout: Layout,
    source: Source,
    origin: Option<SourceId>,
}

impl CopiedItem {
    /// Where it was copied.
    pub fn layout(&self) -> Layout {
        self.layout
    }

    /// For another collection, where each paste makes a new source. None for
    /// what shows a scene, which other collections do not have.
    pub fn without_origin(self) -> Option<Self> {
        let origin = None;
        self.source
            .scene
            .is_none()
            .then_some(Self { origin, ..self })
    }
}

/// Where to move an item in the drawing order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Move {
    Forward,
    Backward,
    Front,
    Back,
}

/// A scene collection: every scene and the sources they use.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Collection {
    scenes: Vec<Scene>,
    sources: BTreeMap<SourceId, Source>,
    /// Desktop sound and microphones, heard in every scene (AUD-02).
    #[serde(default)]
    global_audio: Vec<SourceId>,
    #[serde(default)]
    transition: Transition,
    /// What plugins and scripts keep with these scenes (PLG-02).
    #[serde(default)]
    pub plugin_data: Map<String, Value>,
    current: SceneId,
    next_id: u64,
}

impl Default for Collection {
    fn default() -> Self {
        let id = SceneId(1);
        Self {
            scenes: vec![Scene {
                id,
                name: "Scene 1".into(),
                horizontal: Group::default(),
                vertical: Group::default(),
                hotkey: None,
                transition: None,
            }],
            sources: BTreeMap::new(),
            global_audio: Vec::new(),
            transition: Transition::default(),
            plugin_data: Map::new(),
            current: id,
            next_id: 2,
        }
    }
}

impl Collection {
    /// `libobs` has this many channels for sound outside scenes.
    pub const MAX_GLOBAL_AUDIO: usize = 6;

    pub fn global_audio(&self) -> &[SourceId] {
        &self.global_audio
    }

    pub fn scenes(&self) -> &[Scene] {
        &self.scenes
    }

    pub fn sources(&self) -> &BTreeMap<SourceId, Source> {
        &self.sources
    }

    pub fn scene(&self, id: SceneId) -> Result<&Scene, ModelError> {
        self.scenes
            .iter()
            .find(|scene| scene.id == id)
            .ok_or(ModelError::NoScene)
    }

    /// The scene that both outputs show (ORI-07).
    pub fn current(&self) -> &Scene {
        self.scene(self.current)
            .expect("the current scene always exists")
    }

    pub fn select(&mut self, id: SceneId) -> Result<(), ModelError> {
        self.scene(id)?;
        self.current = id;
        Ok(())
    }

    /// Adds an empty scene. The name gets a number if it is already used.
    pub fn add_scene(&mut self, name: &str) -> Result<SceneId, ModelError> {
        let name = self.free_scene_name(clean_name(name)?, None);
        let id = SceneId(self.new_id());
        self.scenes.push(Scene {
            id,
            name,
            horizontal: Group::default(),
            vertical: Group::default(),
            hotkey: None,
            transition: None,
        });
        Ok(id)
    }

    /// Adds a copy of a scene after it. Both show the same sources.
    pub fn duplicate_scene(&mut self, id: SceneId) -> Result<SceneId, ModelError> {
        let mut copy = self.scene(id)?.clone();
        copy.id = SceneId(self.new_id());
        copy.name = self.free_scene_name(copy.name, None);
        // One key for two scenes would be a surprise.
        copy.hotkey = None;
        for layout in Layout::ALL {
            let group = copy.group_mut(layout);
            let mut bundles = BTreeMap::new();
            for bundle in &mut group.bundles {
                let new = ItemId(self.new_id());
                bundles.insert(std::mem::replace(&mut bundle.id, new), new);
            }
            for item in &mut group.items {
                item.id = ItemId(self.new_id());
                item.bundle = item.bundle.and_then(|old| bundles.get(&old).copied());
            }
        }
        let new = copy.id;
        let index = self.scenes.iter().position(|scene| scene.id == id);
        self.scenes.insert(index.map_or(0, |index| index + 1), copy);
        Ok(new)
    }

    /// Moves a scene one place up or down in the list, if there is a place.
    pub fn move_scene(&mut self, id: SceneId, up: bool) -> Result<(), ModelError> {
        let index = self.scenes.iter().position(|scene| scene.id == id);
        let index = index.ok_or(ModelError::NoScene)?;
        let other = if up {
            index.checked_sub(1)
        } else {
            Some(index + 1).filter(|&other| other < self.scenes.len())
        };
        if let Some(other) = other {
            self.scenes.swap(index, other);
        }
        Ok(())
    }

    /// Moves a scene to a position in the list, or to its end.
    pub fn place_scene(&mut self, id: SceneId, index: usize) -> Result<(), ModelError> {
        let from = self.scenes.iter().position(|scene| scene.id == id);
        let scene = self.scenes.remove(from.ok_or(ModelError::NoScene)?);
        self.scenes.insert(index.min(self.scenes.len()), scene);
        Ok(())
    }

    pub fn rename_scene(&mut self, id: SceneId, name: &str) -> Result<(), ModelError> {
        let name = self.free_scene_name(clean_name(name)?, Some(id));
        self.scene_mut(id)?.name.clone_from(&name);
        if let Some(shown) = self.source_of_scene(id) {
            let name = self.free_source_name(name, Some(shown));
            self.source_mut(shown)?.name = name;
        }
        Ok(())
    }

    /// Deletes a scene with both layouts (EDT-04). The last scene must stay.
    pub fn remove_scene(&mut self, id: SceneId) -> Result<(), ModelError> {
        let index = self
            .scenes
            .iter()
            .position(|scene| scene.id == id)
            .ok_or(ModelError::NoScene)?;
        if self.scenes.len() == 1 {
            return Err(ModelError::LastScene);
        }
        self.scenes.remove(index);
        let sources = &self.sources;
        for scene in &mut self.scenes {
            for layout in Layout::ALL {
                let items = &mut scene.group_mut(layout).items;
                items.retain(|item| sources[&item.source].scene != Some(id));
            }
        }
        if self.current == id {
            self.current = self.scenes[index.min(self.scenes.len() - 1)].id;
        }
        self.drop_unused_sources();
        Ok(())
    }

    /// Adds a new source in front of one layout (EDT-03). It fills the canvas.
    pub fn add_source(
        &mut self,
        scene: SceneId,
        layout: Layout,
        name: &str,
        kind: &str,
        settings: Map<String, Value>,
    ) -> Result<ItemId, ModelError> {
        self.scene(scene)?;
        let source = self.new_source(name, kind, settings)?;
        self.add_item(scene, layout, source)
    }

    // For importing, which adds everything at once.

    /// Has no current scene until one is added and selected.
    pub(crate) fn without_scenes() -> Self {
        Self {
            scenes: Vec::new(),
            ..Self::default()
        }
    }

    pub(crate) fn push_scene(&mut self, name: &str) -> SceneId {
        let id = SceneId(self.new_id());
        let name = clean_name(name).unwrap_or_else(|_| "Scene".into());
        let name = free_name(name, |name| self.scenes.iter().any(|s| s.name == name));
        self.scenes.push(Scene {
            id,
            name,
            horizontal: Group::default(),
            vertical: Group::default(),
            hotkey: None,
            transition: None,
        });
        id
    }

    /// Adds a source that no scene shows yet: add an item for it next.
    pub fn push_source(&mut self, mut source: Source) -> SourceId {
        let name = clean_name(&source.name).unwrap_or_else(|_| "Source".into());
        source.name = self.free_source_name(name, None);
        let id = SourceId(self.new_id());
        self.sources.insert(id, source);
        id
    }

    /// Ignores more than [`Self::MAX_GLOBAL_AUDIO`].
    pub(crate) fn push_global_audio(&mut self, source: SourceId) {
        if self.global_audio.len() < Self::MAX_GLOBAL_AUDIO {
            self.global_audio.push(source);
        }
    }

    pub fn new_filter_id(&mut self) -> FilterId {
        FilterId(self.new_id())
    }

    /// Adds sound that is heard in every scene, such as a microphone.
    pub fn add_global_audio(&mut self, name: &str, kind: &str) -> Result<SourceId, ModelError> {
        if self.global_audio.len() == Self::MAX_GLOBAL_AUDIO {
            return Err(ModelError::TooManyGlobalAudio);
        }
        let source = self.new_source(name, kind, Map::new())?;
        self.global_audio.push(source);
        Ok(source)
    }

    pub fn remove_global_audio(&mut self, id: SourceId) -> Result<(), ModelError> {
        let index = self
            .global_audio
            .iter()
            .position(|&source| source == id)
            .ok_or(ModelError::NoSource)?;
        self.global_audio.remove(index);
        self.drop_unused_sources();
        Ok(())
    }

    fn new_source(
        &mut self,
        name: &str,
        kind: &str,
        settings: Map<String, Value>,
    ) -> Result<SourceId, ModelError> {
        let name = self.free_source_name(clean_name(name)?, None);
        let id = SourceId(self.new_id());
        self.sources.insert(
            id,
            Source {
                name,
                kind: kind.into(),
                scene: None,
                settings,
                volume: full_volume(),
                muted: false,
                filters: Vec::new(),
                sync_offset_ms: 0,
                monitored: false,
                tracks: first_track(),
                hotkeys: BTreeMap::new(),
            },
        );
        Ok(id)
    }

    /// Adds an existing source in front of a layout, for example to reuse a
    /// camera in another scene.
    pub fn add_item(
        &mut self,
        scene: SceneId,
        layout: Layout,
        source: SourceId,
    ) -> Result<ItemId, ModelError> {
        let shown = self.sources.get(&source).ok_or(ModelError::NoSource)?.scene;
        if shown.is_some_and(|shown| !self.can_show(scene, shown)) {
            return Err(ModelError::SceneInItself);
        }
        let id = ItemId(self.new_id());
        self.scene_mut(scene)?.group_mut(layout).items.push(Item {
            id,
            source,
            rect: Rect::full(layout),
            crop: Crop::default(),
            rotation: 0.0,
            flip: Flip::default(),
            visible: true,
            locked: false,
            bundle: None,
            appear: None,
            vanish: None,
        });
        Ok(id)
    }

    /// Shows a scene inside a layout of another one (SRC-06).
    pub fn add_scene_item(
        &mut self,
        scene: SceneId,
        layout: Layout,
        shown: SceneId,
    ) -> Result<ItemId, ModelError> {
        if !self.can_show(scene, shown) {
            return Err(ModelError::SceneInItself);
        }
        let source = self.scene_source(shown)?;
        self.add_item(scene, layout, source)
    }

    /// The source that shows a scene. There is one at most.
    fn scene_source(&mut self, shown: SceneId) -> Result<SourceId, ModelError> {
        let name = self.scene(shown)?.name.clone();
        if let Some(source) = self.source_of_scene(shown) {
            return Ok(source);
        }
        let source = self.new_source(&name, Source::SCENE, Map::new())?;
        self.source_mut(source)?.scene = Some(shown);
        Ok(source)
    }

    /// Whether `scene` can show the scene `shown` without showing itself.
    pub fn can_show(&self, scene: SceneId, shown: SceneId) -> bool {
        let mut waiting = vec![shown];
        let mut seen = BTreeSet::new();
        while let Some(id) = waiting.pop() {
            if id == scene {
                return false;
            }
            let Ok(inner) = self.scene(id) else {
                continue;
            };
            if seen.insert(id) {
                let groups = Layout::ALL.map(|layout| &inner.group(layout).items);
                let items = groups.into_iter().flatten();
                waiting.extend(items.filter_map(|item| self.sources[&item.source].scene));
            }
        }
        true
    }

    fn source_of_scene(&self, scene: SceneId) -> Option<SourceId> {
        let mut sources = self.sources.iter();
        sources
            .find(|(_, source)| source.scene == Some(scene))
            .map(|(&id, _)| id)
    }

    /// Removes an item, or a bundle with its items, from its layout only (ORI-05).
    pub fn remove_item(&mut self, scene: SceneId, item: ItemId) -> Result<(), ModelError> {
        let (layout, range) = self.find_range(scene, item)?;
        self.scene_mut(scene)?.group_mut(layout).items.drain(range);
        self.drop_unused_sources();
        Ok(())
    }

    /// Removes a source from all scenes and from the global audio.
    pub fn remove_source(&mut self, id: SourceId) {
        self.global_audio.retain(|&source| source != id);
        for scene in &mut self.scenes {
            for layout in Layout::ALL {
                let items = &mut scene.group_mut(layout).items;
                items.retain(|item| item.source != id);
            }
        }
        self.drop_unused_sources();
    }

    /// Sorts the items of a layout from back to front. The items of a bundle stay
    /// together, and items that are not in the list go to the front.
    pub fn set_order(
        &mut self,
        scene: SceneId,
        layout: Layout,
        order: &[ItemId],
    ) -> Result<(), ModelError> {
        let group = self.scene_mut(scene)?.group_mut(layout);
        let place = |item: &Item| order.iter().position(|id| *id == item.id);
        let last = order.len();
        group.items.sort_by_key(|item| place(item).unwrap_or(last));
        group.tidy();
        Ok(())
    }

    /// Makes a bundle of one item. Others can join it.
    pub fn make_bundle(
        &mut self,
        scene: SceneId,
        item: ItemId,
        name: &str,
    ) -> Result<ItemId, ModelError> {
        let name = clean_name(name)?;
        self.leave_bundle(scene, item)?;
        let (layout, index) = self.find(scene, item)?;
        let id = ItemId(self.new_id());
        let group = self.scene_mut(scene)?.group_mut(layout);
        let name = free_name(name, |name| group.bundles.iter().any(|b| b.name == name));
        group.bundles.push(Bundle {
            id,
            name,
            visible: true,
            locked: false,
        });
        group.items[index].bundle = Some(id);
        Ok(id)
    }

    /// Moves an item into a bundle of the same layout, in front of the others.
    pub fn join_bundle(
        &mut self,
        scene: SceneId,
        item: ItemId,
        bundle: ItemId,
    ) -> Result<(), ModelError> {
        let (layout, index) = self.find(scene, item)?;
        let group = self.scene_mut(scene)?.group_mut(layout);
        if group.bundle(bundle).is_none() {
            return Err(ModelError::NoItem);
        }
        let mut item = group.items.remove(index);
        item.bundle = Some(bundle);
        // Without others, the item was the only one and stays where it is.
        let end = group.range(bundle).map_or(index, |range| range.end);
        group.items.insert(end, item);
        group.tidy();
        Ok(())
    }

    /// Takes an item out of its bundle, if it is in one.
    pub fn leave_bundle(&mut self, scene: SceneId, item: ItemId) -> Result<(), ModelError> {
        let (layout, index) = self.find(scene, item)?;
        let group = self.scene_mut(scene)?.group_mut(layout);
        let end = group.range_at(index).end;
        group.items[index].bundle = None;
        group.items[index..end].rotate_left(1);
        group.tidy();
        Ok(())
    }

    /// Makes the items of a bundle separate again.
    pub fn dissolve_bundle(&mut self, scene: SceneId, bundle: ItemId) -> Result<(), ModelError> {
        let layout = self.bundle(scene, bundle)?.0;
        let group = self.scene_mut(scene)?.group_mut(layout);
        for item in &mut group.items {
            item.bundle = item.bundle.filter(|id| *id != bundle);
        }
        group.tidy();
        Ok(())
    }

    pub fn rename_bundle(
        &mut self,
        scene: SceneId,
        bundle: ItemId,
        name: &str,
    ) -> Result<(), ModelError> {
        let name = clean_name(name)?;
        self.bundle_mut(scene, bundle)?.name = name;
        Ok(())
    }

    /// Moves and resizes all items of a bundle, as `from` becomes `to`.
    pub fn place_bundle(
        &mut self,
        scene: SceneId,
        bundle: ItemId,
        from: Rect,
        to: Rect,
    ) -> Result<(), ModelError> {
        let layout = self.bundle(scene, bundle)?.0;
        let group = self.scene_mut(scene)?.group_mut(layout);
        if group.members(bundle).any(|item| group.is_locked(item)) {
            return Err(ModelError::Locked);
        }
        let (across, down) = (to.width / from.width, to.height / from.height);
        let place = |rect: Rect| Rect {
            x: to.x + (rect.x - from.x) * across,
            y: to.y + (rect.y - from.y) * down,
            width: rect.width * across,
            height: rect.height * down,
        };
        if !group
            .members(bundle)
            .all(|item| place(item.rect).is_valid())
        {
            return Err(ModelError::InvalidValue);
        }
        for item in &mut group.items {
            if item.bundle == Some(bundle) {
                item.rect = place(item.rect);
            }
        }
        Ok(())
    }

    /// The layout and bundle for an ID in a scene.
    pub fn bundle(&self, scene: SceneId, id: ItemId) -> Result<(Layout, &Bundle), ModelError> {
        let scene = self.scene(scene)?;
        Layout::ALL
            .into_iter()
            .find_map(|layout| Some((layout, scene.group(layout).bundle(id)?)))
            .ok_or(ModelError::NoItem)
    }

    /// The layout with this item or bundle.
    pub fn layout_of(&self, scene: SceneId, id: ItemId) -> Result<Layout, ModelError> {
        Ok(self.find_range(scene, id)?.0)
    }

    fn bundle_mut(&mut self, scene: SceneId, id: ItemId) -> Result<&mut Bundle, ModelError> {
        let layout = self.bundle(scene, id)?.0;
        let bundles = &mut self.scene_mut(scene)?.group_mut(layout).bundles;
        let bundle = bundles.iter_mut().find(|bundle| bundle.id == id);
        bundle.ok_or(ModelError::NoItem)
    }

    /// Also uses an item's source in the other layout (EDT-10).
    pub fn link(&mut self, scene: SceneId, item: ItemId) -> Result<ItemId, ModelError> {
        let (layout, index) = self.find(scene, item)?;
        let current = self.scene(scene)?;
        let source = current.group(layout).items[index].source;
        if current.is_linked(source) {
            return Err(ModelError::AlreadyLinked);
        }
        self.add_item(scene, layout.other(), source)
    }

    /// Fills the vertical layout with the sources of the horizontal one, linked
    /// (ORI-06). Large pictures are stacked from top to bottom, the cameras first,
    /// and lose their sides or edges where they would not fill their part. Small
    /// ones, such as a title, stay whole and in about the same place.
    ///
    /// Unless `replace` is set, a vertical layout with items stays (EDT-08).
    pub fn create_vertical(
        &mut self,
        scene: SceneId,
        replace: bool,
        look: impl Fn(&Item, &Source) -> Seen,
    ) -> Result<(), ModelError> {
        let current = self.scene(scene)?;
        if !replace && !current.vertical.items.is_empty() {
            return Err(ModelError::NotEmpty);
        }
        let shown = &current.horizontal;
        let looks: Vec<_> = shown
            .items
            .iter()
            .map(|item| look(item, &self.sources[&item.source]))
            .collect();
        let pictures: Vec<_> = shown
            .items
            .iter()
            .zip(&looks)
            .map(|(item, look)| picture_rect(item.rect, look.sizes[0], item.crop))
            .collect();
        let parts: Vec<_> = (0..looks.len())
            .map(|index| {
                let role = looks[index].role;
                let is_full = covers(Layout::Horizontal, pictures[index]);
                let canvas = Rect::full(Layout::Horizontal);
                let is_small = pictures[index].width * pictures[index].height
                    < canvas.width * canvas.height * SMALL;
                match role {
                    _ if !shown.is_shown(&shown.items[index]) => Part::Behind,
                    Role::Still if is_full => Part::Behind,
                    Role::Page if is_full => Part::Over,
                    Role::Camera => Part::Stacked,
                    _ if is_small => Part::Small,
                    _ => Part::Stacked,
                }
            })
            .collect();
        // A page above other pictures has alerts at its edges, so it stays whole.
        // Alone it is the picture.
        let is_alone = !(0..parts.len()).any(|index| {
            shown.is_shown(&shown.items[index])
                && matches!(parts[index], Part::Behind | Part::Stacked)
        });
        let mut stacked: Vec<_> = (0..parts.len())
            .filter(|&index| parts[index] == Part::Stacked)
            .collect();
        stacked.sort_by_key(|&index| looks[index].role != Role::Camera);

        let full = Rect::full(Layout::Vertical);
        let height = full.height / stacked.len().max(1) as f32;
        // Everything gets a new place, so groups would make no sense.
        let mut items = shown.items.clone();
        for (index, item) in items.iter_mut().enumerate() {
            item.visible = shown.is_shown(item);
            item.bundle = None;
            item.rotation = 0.0;
            item.locked = false;
            let [size, tall_size] = looks[index].sizes;
            if size != tall_size {
                // A scene shows its own vertical layout here.
                item.crop = Crop::default();
            }
            item.rect = match stacked.iter().position(|&one| one == index) {
                Some(slot) => Rect {
                    y: slot as f32 * height,
                    height,
                    ..full
                },
                None if parts[index] == Part::Small => small_rect(pictures[index]),
                None => full,
            };
            if parts[index] != Part::Small && (parts[index] != Part::Over || is_alone) {
                item.crop = crop_to_fill(tall_size, item.crop, item.rect);
            }
        }
        for item in &mut items {
            item.id = ItemId(self.new_id());
        }
        self.scene_mut(scene)?.vertical = Group {
            items,
            bundles: Vec::new(),
        };
        self.drop_unused_sources();
        Ok(())
    }

    /// Gives an item its own copy of the source, so that its settings no
    /// longer follow the other layout (EDT-10).
    pub fn unlink(&mut self, scene: SceneId, item: ItemId) -> Result<SourceId, ModelError> {
        let (layout, index) = self.find(scene, item)?;
        let old = self.scene(scene)?.group(layout).items[index].source;
        if !self.scene(scene)?.is_linked(old) {
            return Err(ModelError::NotLinked);
        }
        let id = self.push_copy(self.sources[&old].clone());
        self.scene_mut(scene)?.group_mut(layout).items[index].source = id;
        Ok(id)
    }

    /// Adds a copy of a source that no scene shows yet.
    fn push_copy(&mut self, mut source: Source) -> SourceId {
        self.renumber(&mut source.filters);
        // One key for two sounds would be a surprise.
        source.hotkeys.clear();
        self.push_source(source)
    }

    fn renumber(&mut self, filters: &mut [Filter]) {
        for filter in filters {
            filter.id = self.new_filter_id();
        }
    }

    pub fn copy_item(&self, scene: SceneId, item: ItemId) -> Result<CopiedItem, ModelError> {
        let (layout, item) = self.item(scene, item)?;
        Ok(CopiedItem {
            item: item.clone(),
            layout,
            source: self.sources[&item.source].clone(),
            origin: Some(item.source),
        })
    }

    /// Adds what was copied in front of a layout. It shows the same source,
    /// unless it is to be `separate` or the source is gone.
    pub fn paste_item(
        &mut self,
        scene: SceneId,
        layout: Layout,
        copied: &CopiedItem,
        separate: bool,
    ) -> Result<ItemId, ModelError> {
        let origin = copied.origin.filter(|id| self.sources.contains_key(id));
        let source = match (origin, copied.source.scene) {
            (_, Some(shown)) => self.scene_source(shown)?,
            (Some(origin), None) if !separate => origin,
            _ => self.push_copy(copied.source.clone()),
        };
        let id = self.add_item(scene, layout, source)?;
        let item = self.item_mut(scene, id)?;
        *item = Item {
            id,
            source,
            // The other layout has another shape.
            rect: if layout == copied.layout {
                copied.item.rect
            } else {
                item.rect
            },
            locked: false,
            bundle: None,
            ..copied.item.clone()
        };
        Ok(id)
    }

    /// The layout and item for an ID in a scene.
    pub fn item(&self, scene: SceneId, item: ItemId) -> Result<(Layout, &Item), ModelError> {
        let (layout, index) = self.find(scene, item)?;
        Ok((layout, &self.scene(scene)?.group(layout).items[index]))
    }

    /// Moves or resizes an item. Locked items do not change (EDT-05).
    pub fn set_rect(&mut self, scene: SceneId, item: ItemId, rect: Rect) -> Result<(), ModelError> {
        if !rect.is_valid() {
            return Err(ModelError::InvalidValue);
        }
        self.unlocked_item(scene, item)?.rect = rect;
        Ok(())
    }

    /// Like [`Self::set_rect`], also for locked items. For the app, not the user.
    pub fn place_locked(
        &mut self,
        scene: SceneId,
        item: ItemId,
        rect: Rect,
    ) -> Result<(), ModelError> {
        if !rect.is_valid() {
            return Err(ModelError::InvalidValue);
        }
        self.item_mut(scene, item)?.rect = rect;
        Ok(())
    }

    pub fn set_crop(&mut self, scene: SceneId, item: ItemId, crop: Crop) -> Result<(), ModelError> {
        self.unlocked_item(scene, item)?.crop = crop;
        Ok(())
    }

    pub fn set_rotation(
        &mut self,
        scene: SceneId,
        item: ItemId,
        degrees: f32,
    ) -> Result<(), ModelError> {
        if !degrees.is_finite() {
            return Err(ModelError::InvalidValue);
        }
        self.unlocked_item(scene, item)?.rotation = degrees.rem_euclid(360.0);
        Ok(())
    }

    pub fn set_flip(&mut self, scene: SceneId, item: ItemId, flip: Flip) -> Result<(), ModelError> {
        self.unlocked_item(scene, item)?.flip = flip;
        Ok(())
    }

    /// Gives an item the place of another one, which can be in another scene or
    /// layout.
    pub fn place_like(
        &mut self,
        scene: SceneId,
        item: ItemId,
        place: &Place,
    ) -> Result<(), ModelError> {
        self.unlocked_item(scene, item)?.set_place(place);
        Ok(())
    }

    /// Like [`Self::place_like`], also for locked items. For the app, not the user.
    pub fn set_place_locked(
        &mut self,
        scene: SceneId,
        item: ItemId,
        place: &Place,
    ) -> Result<(), ModelError> {
        if !place.is_valid() {
            return Err(ModelError::InvalidValue);
        }
        self.item_mut(scene, item)?.set_place(place);
        Ok(())
    }

    /// Shows or hides an item or a bundle.
    pub fn set_visible(
        &mut self,
        scene: SceneId,
        item: ItemId,
        visible: bool,
    ) -> Result<(), ModelError> {
        match self.item_mut(scene, item) {
            Ok(item) => item.visible = visible,
            Err(_) => self.bundle_mut(scene, item)?.visible = visible,
        }
        Ok(())
    }

    /// Sets how an item appears, or how it vanishes if `show` is false.
    pub fn set_item_transition(
        &mut self,
        scene: SceneId,
        item: ItemId,
        show: bool,
        transition: Option<Transition>,
    ) -> Result<(), ModelError> {
        let transition = transition.map(Transition::checked).transpose()?;
        let item = self.item_mut(scene, item)?;
        if show {
            item.appear = transition;
        } else {
            item.vanish = transition;
        }
        Ok(())
    }

    /// Locks or unlocks an item or a bundle.
    pub fn set_locked(
        &mut self,
        scene: SceneId,
        item: ItemId,
        locked: bool,
    ) -> Result<(), ModelError> {
        match self.item_mut(scene, item) {
            Ok(item) => item.locked = locked,
            Err(_) => self.bundle_mut(scene, item)?.locked = locked,
        }
        Ok(())
    }

    /// Changes the drawing order within the item's own layout, or within its
    /// bundle. A bundle moves with all its items.
    pub fn reorder(&mut self, scene: SceneId, item: ItemId, to: Move) -> Result<(), ModelError> {
        let (layout, own) = self.find_range(scene, item)?;
        let group = self.scene_mut(scene)?.group_mut(layout);
        let bundle = group.items[own.start].bundle.filter(|id| *id != item);
        let all = match bundle {
            Some(bundle) => group.range(bundle).ok_or(ModelError::NoItem)?,
            None => 0..group.items.len(),
        };
        // What it changes places with.
        let next_to = |index: usize| match bundle {
            Some(_) => index..index + 1,
            None => group.range_at(index),
        };
        let other = match to {
            Move::Forward if own.end < all.end => next_to(own.end),
            Move::Backward if own.start > all.start => next_to(own.start - 1),
            Move::Front => own.end..all.end,
            Move::Back => all.start..own.start,
            _ => return Ok(()),
        };
        let start = own.start.min(other.start);
        let end = own.end.max(other.end);
        let first = if own.start == start { own } else { other };
        group.items[start..end].rotate_left(first.len());
        Ok(())
    }

    /// Draws an item or a group directly in front of another one, or behind it.
    /// An item of a group stays in it. The other one stands for its group if that
    /// is another group.
    pub fn place_beside(
        &mut self,
        scene: SceneId,
        item: ItemId,
        other: ItemId,
        in_front: bool,
    ) -> Result<(), ModelError> {
        let (layout, own) = self.find_range(scene, item)?;
        let (other_layout, mut other) = self.find_range(scene, other)?;
        if other_layout != layout {
            return Err(ModelError::NoItem);
        }
        let group = self.scene_mut(scene)?.group_mut(layout);
        match group.items[own.start].bundle.filter(|id| *id != item) {
            Some(bundle) => {
                let all = group.range(bundle).ok_or(ModelError::NoItem)?;
                if !all.contains(&other.start) {
                    return Ok(());
                }
            }
            None => other = group.range_at(other.start),
        }
        let to = if in_front { other.end } else { other.start };
        if to <= own.start {
            group.items[to..own.end].rotate_right(own.len());
        } else if to >= own.end {
            group.items[own.start..to].rotate_left(own.len());
        }
        Ok(())
    }

    pub fn rename_source(&mut self, id: SourceId, name: &str) -> Result<(), ModelError> {
        let name = self.free_source_name(clean_name(name)?, Some(id));
        let old = std::mem::replace(&mut self.source_mut(id)?.name, name.clone());
        // A compressor that listens to another source knows it by name (AUD-09).
        for filter in self.sources.values_mut().flat_map(|s| &mut s.filters) {
            if let Some(Value::String(source)) = filter.settings.get_mut("sidechain_source")
                && *source == old
            {
                source.clone_from(&name);
            }
        }
        Ok(())
    }

    /// Replaces the settings of a source, in every layout that uses it.
    pub fn set_source_settings(
        &mut self,
        id: SourceId,
        settings: Map<String, Value>,
    ) -> Result<(), ModelError> {
        self.source_mut(id)?.settings = settings;
        Ok(())
    }

    /// Sets the linear volume, from silent (0.0) to unchanged (1.0).
    pub fn set_volume(&mut self, id: SourceId, volume: f32) -> Result<(), ModelError> {
        if !(0.0..=1.0).contains(&volume) {
            return Err(ModelError::InvalidValue);
        }
        self.source_mut(id)?.volume = volume;
        Ok(())
    }

    pub fn set_muted(&mut self, id: SourceId, muted: bool) -> Result<(), ModelError> {
        self.source_mut(id)?.muted = muted;
        Ok(())
    }

    /// Delays the sound, or plays it earlier if negative.
    pub fn set_sync_offset(&mut self, id: SourceId, ms: i32) -> Result<(), ModelError> {
        if !(-950..=20_000).contains(&ms) {
            return Err(ModelError::InvalidValue);
        }
        self.source_mut(id)?.sync_offset_ms = ms;
        Ok(())
    }

    pub fn set_monitored(&mut self, id: SourceId, on: bool) -> Result<(), ModelError> {
        self.source_mut(id)?.monitored = on;
        Ok(())
    }

    /// Puts the sound on one of the tracks, from 0, or takes it off.
    pub fn set_track(&mut self, id: SourceId, track: u32, on: bool) -> Result<(), ModelError> {
        let source = self.source_mut(id)?;
        if track < Source::TRACKS {
            let bit = 1 << track;
            source.tracks = if on {
                source.tracks | bit
            } else {
                source.tracks & !bit
            };
        }
        Ok(())
    }

    pub fn set_scene_hotkey(
        &mut self,
        scene: SceneId,
        keys: Option<Shortcut>,
    ) -> Result<(), ModelError> {
        self.scene_mut(scene)?.hotkey = keys;
        Ok(())
    }

    pub fn set_sound_hotkey(
        &mut self,
        source: SourceId,
        action: SoundAction,
        keys: Option<Shortcut>,
    ) -> Result<(), ModelError> {
        let hotkeys = &mut self.source_mut(source)?.hotkeys;
        match keys {
            Some(keys) => hotkeys.insert(action, keys),
            None => hotkeys.remove(&action),
        };
        Ok(())
    }

    /// Adds a filter after the others.
    pub fn add_filter(
        &mut self,
        source: SourceId,
        name: &str,
        kind: &str,
    ) -> Result<FilterId, ModelError> {
        let id = FilterId(self.new_id());
        let filters = &mut self.source_mut(source)?.filters;
        let name = free_name(clean_name(name)?, |name| {
            filters.iter().any(|filter| filter.name == name)
        });
        filters.push(Filter {
            id,
            name,
            kind: kind.into(),
            settings: Map::new(),
            enabled: true,
        });
        Ok(id)
    }

    /// Replaces all filters of a source.
    pub fn set_filters(&mut self, id: SourceId, filters: Vec<Filter>) -> Result<(), ModelError> {
        self.source_mut(id)?.filters = filters;
        Ok(())
    }

    /// Adds copies of filters after the others.
    pub fn paste_filters(&mut self, id: SourceId, copied: &[Filter]) -> Result<(), ModelError> {
        let mut filters = self.source_mut(id)?.filters.clone();
        let mut copied = copied.to_vec();
        self.renumber(&mut copied);
        for mut filter in copied {
            filter.name = free_name(filter.name, |name| {
                filters.iter().any(|other| other.name == name)
            });
            filters.push(filter);
        }
        self.set_filters(id, filters)
    }

    pub fn remove_filter(&mut self, source: SourceId, filter: FilterId) -> Result<(), ModelError> {
        self.filter_mut(source, filter)?;
        self.source_mut(source)?.filters.retain(|f| f.id != filter);
        Ok(())
    }

    /// Moves a filter to the place before it.
    pub fn move_filter_up(&mut self, source: SourceId, filter: FilterId) -> Result<(), ModelError> {
        let filters = &mut self.source_mut(source)?.filters;
        let index = filters.iter().position(|f| f.id == filter);
        let index = index.ok_or(ModelError::NoSource)?;
        filters.swap(index, index.saturating_sub(1));
        Ok(())
    }

    pub fn set_filter_enabled(
        &mut self,
        source: SourceId,
        filter: FilterId,
        on: bool,
    ) -> Result<(), ModelError> {
        self.filter_mut(source, filter)?.enabled = on;
        Ok(())
    }

    pub fn set_filter_settings(
        &mut self,
        source: SourceId,
        filter: FilterId,
        settings: Map<String, Value>,
    ) -> Result<(), ModelError> {
        self.filter_mut(source, filter)?.settings = settings;
        Ok(())
    }

    fn filter_mut(
        &mut self,
        source: SourceId,
        filter: FilterId,
    ) -> Result<&mut Filter, ModelError> {
        let filters = &mut self.source_mut(source)?.filters;
        filters
            .iter_mut()
            .find(|f| f.id == filter)
            .ok_or(ModelError::NoSource)
    }

    pub fn transition(&self) -> &Transition {
        &self.transition
    }

    pub fn set_transition(&mut self, transition: Transition) -> Result<(), ModelError> {
        self.transition = transition.checked()?;
        Ok(())
    }

    /// How a scene appears.
    pub fn transition_to<'a>(&'a self, scene: &'a Scene) -> &'a Transition {
        scene.transition.as_ref().unwrap_or(&self.transition)
    }

    /// Gives a scene its own transition, or `None` for the one of all scenes.
    pub fn set_scene_transition(
        &mut self,
        id: SceneId,
        transition: Option<Transition>,
    ) -> Result<(), ModelError> {
        let transition = transition.map(Transition::checked).transpose()?;
        self.scene_mut(id)?.transition = transition;
        Ok(())
    }

    /// Repairs what a damaged or hand-edited file could break. Returns whether
    /// the collection can be used.
    pub(crate) fn repair(&mut self) -> bool {
        let sources = &self.sources;
        for scene in &mut self.scenes {
            for layout in Layout::ALL {
                let group = scene.group_mut(layout);
                group
                    .items
                    .retain(|item| sources.contains_key(&item.source) && item.rect.is_valid());
                group.tidy();
            }
        }
        self.global_audio.retain(|id| sources.contains_key(id));
        self.global_audio.truncate(Self::MAX_GLOBAL_AUDIO);
        for source in self.sources.values_mut() {
            if !(0.0..=1.0).contains(&source.volume) {
                source.volume = full_volume();
            }
        }
        let highest = self
            .scenes
            .iter()
            .flat_map(|scene| {
                let items = Layout::ALL.into_iter().flat_map(|layout| {
                    let group = scene.group(layout);
                    let items = group.items.iter().map(|item| item.id.0);
                    items.chain(group.bundles.iter().map(|bundle| bundle.id.0))
                });
                items.chain([scene.id.0])
            })
            .chain(self.sources.keys().map(|id| id.0))
            .chain(
                self.sources
                    .values()
                    .flat_map(|source| source.filters.iter().map(|filter| filter.id.0)),
            )
            .max()
            .unwrap_or(0);
        self.next_id = self.next_id.max(highest.saturating_add(1));
        self.drop_unused_sources();
        let Some(first) = self.scenes.first() else {
            return false;
        };
        if self.scene(self.current).is_err() {
            self.current = first.id;
        }
        true
    }

    fn new_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    fn scene_mut(&mut self, id: SceneId) -> Result<&mut Scene, ModelError> {
        self.scenes
            .iter_mut()
            .find(|scene| scene.id == id)
            .ok_or(ModelError::NoScene)
    }

    fn source_mut(&mut self, id: SourceId) -> Result<&mut Source, ModelError> {
        self.sources.get_mut(&id).ok_or(ModelError::NoSource)
    }

    fn item_mut(&mut self, scene: SceneId, item: ItemId) -> Result<&mut Item, ModelError> {
        let (layout, index) = self.find(scene, item)?;
        Ok(&mut self.scene_mut(scene)?.group_mut(layout).items[index])
    }

    fn unlocked_item(&mut self, scene: SceneId, item: ItemId) -> Result<&mut Item, ModelError> {
        let (layout, found) = self.item(scene, item)?;
        if self.scene(scene)?.group(layout).is_locked(found) {
            return Err(ModelError::Locked);
        }
        self.item_mut(scene, item)
    }

    fn find(&self, scene: SceneId, item: ItemId) -> Result<(Layout, usize), ModelError> {
        let scene = self.scene(scene)?;
        Layout::ALL
            .into_iter()
            .find_map(|layout| {
                let items = &scene.group(layout).items;
                Some((layout, items.iter().position(|i| i.id == item)?))
            })
            .ok_or(ModelError::NoItem)
    }

    /// The layout of an item or a bundle, and its place in the drawing order.
    fn find_range(&self, scene: SceneId, id: ItemId) -> Result<(Layout, Range<usize>), ModelError> {
        let scene = self.scene(scene)?;
        Layout::ALL
            .into_iter()
            .find_map(|layout| Some((layout, scene.group(layout).range(id)?)))
            .ok_or(ModelError::NoItem)
    }

    /// Call this after items were removed. Also forgets empty bundles.
    fn drop_unused_sources(&mut self) {
        for scene in &mut self.scenes {
            for layout in Layout::ALL {
                scene.group_mut(layout).tidy();
            }
        }
        let (scenes, global_audio) = (&self.scenes, &self.global_audio);
        self.sources.retain(|id, _| {
            global_audio.contains(id)
                || scenes.iter().any(|scene| {
                    Layout::ALL
                        .iter()
                        .any(|&layout| scene.group(layout).items.iter().any(|i| i.source == *id))
                })
        });
    }

    fn free_scene_name(&self, name: String, except: Option<SceneId>) -> String {
        free_name(name, |name| {
            self.scenes
                .iter()
                .any(|scene| Some(scene.id) != except && scene.name == name)
        })
    }

    fn free_source_name(&self, name: String, except: Option<SourceId>) -> String {
        free_name(name, |name| {
            self.sources
                .iter()
                .any(|(id, source)| Some(*id) != except && source.name == name)
        })
    }
}

fn clean_name(name: &str) -> Result<String, ModelError> {
    let name = name.trim();
    if name.is_empty() || name.contains('\0') {
        return Err(ModelError::InvalidName);
    }
    Ok(name.into())
}

/// Adds the lowest free number to a name that is in use.
fn free_name(name: String, used: impl Fn(&str) -> bool) -> String {
    if !used(&name) {
        return name;
    }
    (2..)
        .map(|number| format!("{name} ({number})"))
        .find(|name| !used(name))
        .expect("there are more numbers than names")
}

/// Why a change was refused. Nothing changes when an error is returned.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModelError {
    NoScene,
    NoSource,
    NoItem,
    LastScene,
    NotEmpty,
    TooManyGlobalAudio,
    SceneInItself,
    Locked,
    AlreadyLinked,
    NotLinked,
    InvalidName,
    InvalidValue,
}

impl fmt::Display for ModelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NoScene => "That scene no longer exists.",
            Self::NoSource | Self::NoItem => "That source no longer exists.",
            Self::TooManyGlobalAudio => "Up to 6 sounds can play in every scene.",
            Self::SceneInItself => "A scene cannot show itself.",
            Self::NotEmpty => "The vertical layout already has sources.",
            Self::LastScene => "You need at least one scene.",
            Self::Locked => "This source is locked. Unlock it to change it.",
            Self::AlreadyLinked => "This source is already in both layouts.",
            Self::NotLinked => "This source is only in one layout.",
            Self::InvalidName => "Enter a name.",
            Self::InvalidValue => "That value is out of range.",
        })
    }
}

impl std::error::Error for ModelError {}

#[cfg(test)]
mod tests {
    use super::*;
    use Layout::{Horizontal, Vertical};

    fn with_camera() -> (Collection, SceneId, ItemId) {
        let mut collection = Collection::default();
        let scene = collection.current().id;
        let item = collection
            .add_source(scene, Horizontal, "Camera", "dshow_input", Map::new())
            .unwrap();
        (collection, scene, item)
    }

    #[test]
    fn a_corner_is_wide_and_inside_the_picture() {
        for layout in Layout::ALL {
            let (full, corner) = (Rect::full(layout), Rect::corner(layout));
            assert!(corner.is_valid());
            assert!((corner.width / corner.height - 16.0 / 9.0).abs() < 0.001);
            assert!(corner.x > full.width / 3.0 && corner.y > full.height / 2.0);
            assert!(corner.x + corner.width < full.width);
            assert!(corner.y + corner.height < full.height);
        }
    }

    #[test]
    fn a_picture_covers_the_layout_or_is_whole() {
        let place = Place {
            rect: Rect {
                x: 10.0,
                y: 10.0,
                width: 160.0,
                height: 90.0,
            },
            crop: Crop::default(),
            rotation: 0.0,
            flip: Flip::default(),
        };
        let covering = place.enlarged(Vertical, (1920, 1080), true);
        assert_eq!(covering.rect, Rect::full(Vertical));
        // 9:16 of a picture that is 1080 high.
        let shown = 1920 - covering.crop.left - covering.crop.right;
        assert!((607..=609).contains(&shown), "{shown}");
        let whole = covering.enlarged(Vertical, (1920, 1080), false);
        assert_eq!(whole.rect, Rect::full(Vertical));
        assert_eq!(whole.crop, Crop::default());
        // On its side, the box is as wide as the layout is high.
        let turned = Place {
            rotation: 270.0,
            ..place
        }
        .enlarged(Vertical, (1920, 1080), true);
        let full = Rect::full(Vertical);
        assert_eq!(turned.rect.width, full.height);
        assert_eq!(turned.rect.x + turned.rect.width / 2.0, full.width / 2.0);
        assert_eq!(turned.rect.y + turned.rect.height / 2.0, full.height / 2.0);
        assert_eq!(turned.crop, Crop::default());
    }

    #[test]
    fn a_source_is_added_to_one_layout_only() {
        let (collection, ..) = with_camera();
        assert_eq!(collection.current().horizontal.items.len(), 1);
        assert!(collection.current().vertical.items.is_empty());
    }

    fn names(collection: &Collection) -> Vec<&str> {
        let items = &collection.current().horizontal.items;
        let name = |item: &Item| &collection.sources()[&item.source].name[..];
        items.iter().map(name).collect()
    }

    #[test]
    fn a_bundle_is_handled_as_one() {
        let mut collection = Collection::default();
        let scene = collection.current().id;
        let [a, b, c, d] = ["a", "b", "c", "d"].map(|name| {
            let added = collection.add_source(scene, Horizontal, name, "image", Map::new());
            added.unwrap()
        });
        let bundle = collection.make_bundle(scene, a, "Pair").unwrap();
        collection.join_bundle(scene, c, bundle).unwrap();
        assert_eq!(names(&collection), ["a", "c", "b", "d"]);

        // Moves past others as a whole, and inside itself.
        collection.reorder(scene, bundle, Move::Forward).unwrap();
        assert_eq!(names(&collection), ["b", "a", "c", "d"]);
        collection.reorder(scene, d, Move::Backward).unwrap();
        assert_eq!(names(&collection), ["b", "d", "a", "c"]);
        collection.reorder(scene, a, Move::Front).unwrap();
        collection.reorder(scene, a, Move::Forward).unwrap();
        assert_eq!(names(&collection), ["b", "d", "c", "a"]);
        collection.reorder(scene, bundle, Move::Back).unwrap();
        assert_eq!(names(&collection), ["c", "a", "b", "d"]);

        // Half the size, at the right.
        let full = Rect::full(Horizontal);
        let half = Rect {
            x: 960.0,
            y: 0.0,
            width: 960.0,
            height: 540.0,
        };
        collection.place_bundle(scene, bundle, full, half).unwrap();
        assert_eq!(collection.item(scene, a).unwrap().1.rect, half);
        assert_eq!(collection.item(scene, b).unwrap().1.rect, full);

        // Hides and locks its items, which keep their own state.
        collection.set_visible(scene, bundle, false).unwrap();
        collection.set_locked(scene, bundle, true).unwrap();
        let group = &collection.current().horizontal;
        let item = collection.item(scene, a).unwrap().1;
        assert!(item.visible && !group.is_shown(item));
        assert_eq!(collection.set_rect(scene, a, full), Err(ModelError::Locked));

        // Ends with its last item.
        collection.leave_bundle(scene, c).unwrap();
        assert_eq!(names(&collection), ["a", "c", "b", "d"]);
        collection.leave_bundle(scene, a).unwrap();
        assert!(collection.current().horizontal.bundles.is_empty());

        let bundle = collection.make_bundle(scene, b, "Pair").unwrap();
        collection.join_bundle(scene, d, bundle).unwrap();
        collection.remove_item(scene, bundle).unwrap();
        assert_eq!(names(&collection), ["a", "c"]);
        assert_eq!(collection.sources().len(), 2);
    }

    #[test]
    fn an_item_can_get_the_place_of_another() {
        let (mut collection, scene, item) = with_camera();
        let linked = collection.link(scene, item).unwrap();
        let flip = Flip {
            across: true,
            down: false,
        };
        collection.set_flip(scene, item, flip).unwrap();
        collection.set_rotation(scene, item, 90.0).unwrap();
        collection.set_visible(scene, item, false).unwrap();
        let copied = collection.item(scene, item).unwrap().1.place();
        collection.place_like(scene, linked, &copied).unwrap();

        let (_, other) = collection.item(scene, linked).unwrap();
        assert_eq!((other.id, other.visible), (linked, true));
        assert_eq!((other.flip, other.rotation), (flip, 90.0));
        assert_eq!(other.rect, Rect::full(Horizontal));
        collection.set_locked(scene, linked, true).unwrap();
        let refused = collection.place_like(scene, linked, &copied);
        assert_eq!(refused, Err(ModelError::Locked));
    }

    #[test]
    fn linked_items_share_the_source_but_not_the_placement() {
        let (mut collection, scene, item) = with_camera();
        let linked = collection.link(scene, item).unwrap();
        assert_eq!(collection.link(scene, item), Err(ModelError::AlreadyLinked));

        let rect = Rect {
            x: 5.0,
            y: 6.0,
            width: 70.0,
            height: 80.0,
        };
        collection.set_rect(scene, item, rect).unwrap();
        collection.set_visible(scene, item, false).unwrap();

        let (layout, other) = collection.item(scene, linked).unwrap();
        assert_eq!(layout, Vertical);
        assert_eq!(other.rect, Rect::full(Vertical));
        assert!(other.visible);
        assert_eq!(collection.sources().len(), 1);
    }

    #[test]
    fn a_copied_source_is_shared_or_separate() {
        let (mut collection, scene, item) = with_camera();
        let small = Rect {
            width: 320.0,
            height: 180.0,
            ..Rect::full(Horizontal)
        };
        collection.set_rect(scene, item, small).unwrap();
        collection.set_locked(scene, item, true).unwrap();
        let camera = collection.item(scene, item).unwrap().1.source;
        collection.add_filter(camera, "Key", "key").unwrap();
        let copied = collection.copy_item(scene, item).unwrap();

        let other = collection.add_scene("Other").unwrap();
        let mut paste = |layout, separate| {
            let id = collection.paste_item(other, layout, &copied, separate);
            collection.item(other, id.unwrap()).unwrap().1.clone()
        };
        let shared = paste(Horizontal, false);
        assert_eq!((shared.source, shared.rect), (camera, small));
        assert!(!shared.locked);
        assert_eq!(paste(Vertical, false).rect, Rect::full(Vertical));
        let separate = paste(Horizontal, true).source;
        assert_ne!(separate, camera);
        let sources = collection.sources();
        assert_eq!(sources[&separate].name, "Camera (2)");
        assert_ne!(
            sources[&separate].filters[0].id,
            sources[&camera].filters[0].id
        );

        // Another collection has no such source.
        let mut new = Collection::default();
        let scene = new.current().id;
        new.paste_item(scene, Vertical, &copied, false).unwrap();
        assert_eq!(new.sources().len(), 1);
    }

    #[test]
    fn pasted_filters_come_after_the_others() {
        let (mut collection, scene, item) = with_camera();
        let camera = collection.item(scene, item).unwrap().1.source;
        collection.add_filter(camera, "Key", "key").unwrap();
        let filters = collection.sources()[&camera].filters.clone();
        collection.paste_filters(camera, &filters).unwrap();
        let filters = &collection.sources()[&camera].filters;
        let names: Vec<_> = filters.iter().map(|filter| &filter.name[..]).collect();
        assert_eq!(names, ["Key", "Key (2)"]);
        assert_ne!(filters[0].id, filters[1].id);
    }

    #[test]
    fn scenes_can_be_duplicated_and_moved() {
        let (mut collection, scene, item) = with_camera();
        let bundle = collection.make_bundle(scene, item, "Group").unwrap();
        collection.add_scene("Last").unwrap();
        let copy = collection.duplicate_scene(scene).unwrap();
        let names = |collection: &Collection| {
            let scenes = collection.scenes().iter();
            scenes.map(|scene| scene.name.clone()).collect::<Vec<_>>()
        };
        assert_eq!(names(&collection), ["Scene 1", "Scene 1 (2)", "Last"]);
        let group = &collection.scene(copy).unwrap().horizontal;
        assert_eq!(group.items[0].bundle, Some(group.bundles[0].id));
        assert_ne!(group.bundles[0].id, bundle);
        assert_eq!(collection.sources().len(), 1);

        collection.move_scene(copy, true).unwrap();
        collection.move_scene(copy, true).unwrap();
        assert_eq!(names(&collection), ["Scene 1 (2)", "Scene 1", "Last"]);
        collection.move_scene(copy, false).unwrap();
        assert_eq!(names(&collection), ["Scene 1", "Scene 1 (2)", "Last"]);
    }

    #[test]
    fn unlinking_makes_the_settings_independent() {
        let (mut collection, scene, item) = with_camera();
        let linked = collection.link(scene, item).unwrap();
        let copy = collection.unlink(scene, linked).unwrap();
        assert_eq!(collection.unlink(scene, item), Err(ModelError::NotLinked));

        collection.set_muted(copy, true).unwrap();
        let original = collection.item(scene, item).unwrap().1.source;
        assert!(!collection.sources()[&original].muted);
        assert_eq!(collection.sources()[&copy].name, "Camera (2)");
    }

    #[test]
    fn finds_the_same_microphone() {
        let mut collection = Collection::default();
        let ids = [(); 3].map(|()| collection.add_global_audio("Mic", "microphone").unwrap());
        let device = |name: &str| Map::from_iter([("device_id".to_owned(), name.into())]);
        collection
            .set_source_settings(ids[1], device("default"))
            .unwrap();
        collection
            .set_source_settings(ids[2], device("usb"))
            .unwrap();
        let [first, second, third] = ids.map(|id| &collection.sources()[&id]);
        assert!(first.is_same_input(second), "both take the default one");
        assert!(!first.is_same_input(third));
    }

    #[test]
    fn removing_from_one_layout_keeps_the_other() {
        let (mut collection, scene, item) = with_camera();
        let linked = collection.link(scene, item).unwrap();
        collection.remove_item(scene, item).unwrap();
        assert!(collection.item(scene, linked).is_ok());
        assert_eq!(collection.sources().len(), 1);

        collection.remove_item(scene, linked).unwrap();
        assert!(collection.sources().is_empty(), "nothing uses the camera");
    }

    #[test]
    fn reordering_changes_one_layout_only() {
        let (mut collection, scene, camera) = with_camera();
        let logo = collection
            .add_source(scene, Horizontal, "Logo", "image_source", Map::new())
            .unwrap();
        collection.link(scene, camera).unwrap();
        collection.link(scene, logo).unwrap();
        let before = collection.current().vertical.clone();

        collection.reorder(scene, camera, Move::Front).unwrap();
        let order: Vec<_> = collection
            .current()
            .horizontal
            .items
            .iter()
            .map(|i| i.id)
            .collect();
        assert_eq!(order, [logo, camera]);
        collection.reorder(scene, camera, Move::Forward).unwrap();
        collection.reorder(scene, camera, Move::Back).unwrap();
        let order: Vec<_> = collection
            .current()
            .horizontal
            .items
            .iter()
            .map(|i| i.id)
            .collect();
        assert_eq!(order, [camera, logo]);
        assert_eq!(collection.current().vertical, before);
    }

    #[test]
    fn items_and_scenes_go_to_a_place() {
        let (mut collection, scene, a) = with_camera();
        let mut add = |name| {
            collection
                .add_source(scene, Horizontal, name, "image_source", Map::new())
                .unwrap()
        };
        let (b, c, d) = (add("B"), add("C"), add("D"));
        let order = |collection: &Collection| -> Vec<_> {
            let items = &collection.current().horizontal.items;
            items.iter().map(|item| item.id).collect()
        };
        collection.place_beside(scene, a, c, true).unwrap();
        assert_eq!(order(&collection), [b, c, a, d]);
        collection.place_beside(scene, d, b, false).unwrap();
        assert_eq!(order(&collection), [d, b, c, a]);
        collection.place_beside(scene, d, d, true).unwrap();
        assert_eq!(order(&collection), [d, b, c, a]);

        let bundle = collection.make_bundle(scene, b, "Group").unwrap();
        collection.join_bundle(scene, c, bundle).unwrap();
        // An item of the group stands for all of it.
        collection.place_beside(scene, a, b, false).unwrap();
        assert_eq!(order(&collection), [d, a, b, c]);
        collection.place_beside(scene, bundle, d, false).unwrap();
        assert_eq!(order(&collection), [b, c, d, a]);
        collection.place_beside(scene, b, c, true).unwrap();
        assert_eq!(order(&collection), [c, b, d, a]);
        collection.place_beside(scene, b, a, true).unwrap();
        assert_eq!(order(&collection), [c, b, d, a], "stays in its group");
        collection.place_beside(scene, bundle, c, true).unwrap();
        assert_eq!(order(&collection), [c, b, d, a]);

        let second = collection.add_scene("Second").unwrap();
        let third = collection.add_scene("Third").unwrap();
        let scenes = |collection: &Collection| -> Vec<_> {
            collection.scenes().iter().map(|scene| scene.id).collect()
        };
        collection.place_scene(scene, 2).unwrap();
        assert_eq!(scenes(&collection), [second, third, scene]);
        collection.place_scene(third, 0).unwrap();
        collection.place_scene(third, 99).unwrap();
        assert_eq!(scenes(&collection), [second, scene, third]);
    }

    #[test]
    fn locked_items_cannot_move() {
        let (mut collection, scene, item) = with_camera();
        collection.set_locked(scene, item, true).unwrap();
        let rect = Rect::full(Vertical);
        assert_eq!(
            collection.set_rect(scene, item, rect),
            Err(ModelError::Locked)
        );
        collection.set_visible(scene, item, false).unwrap();
        collection.set_locked(scene, item, false).unwrap();
        collection.set_rect(scene, item, rect).unwrap();
    }

    #[test]
    fn scenes_can_be_added_renamed_and_removed() {
        let mut collection = Collection::default();
        let first = collection.current().id;
        assert_eq!(collection.remove_scene(first), Err(ModelError::LastScene));

        let second = collection.add_scene(" Scene 1 ").unwrap();
        assert_eq!(collection.scene(second).unwrap().name, "Scene 1 (2)");
        assert_eq!(collection.add_scene("  "), Err(ModelError::InvalidName));
        collection.rename_scene(second, "Scene 1 (2)").unwrap();
        assert_eq!(collection.scene(second).unwrap().name, "Scene 1 (2)");

        collection.select(second).unwrap();
        collection.remove_scene(second).unwrap();
        assert_eq!(collection.current().id, first);
    }

    #[test]
    fn invalid_values_change_nothing() {
        let (mut collection, scene, item) = with_camera();
        let before = collection.clone();
        let source = collection.item(scene, item).unwrap().1.source;
        let rect = Rect {
            width: f32::NAN,
            ..Rect::full(Horizontal)
        };
        assert!(collection.set_rect(scene, item, rect).is_err());
        assert!(collection.set_volume(source, 1.5).is_err());
        assert!(collection.set_volume(source, f32::NAN).is_err());
        assert!(collection.set_rotation(scene, item, f32::INFINITY).is_err());
        assert!(collection.add_item(scene, Vertical, SourceId(99)).is_err());
        assert_eq!(collection, before);
    }

    #[test]
    fn vertical_is_made_from_horizontal() {
        let (mut collection, scene, _) = with_camera();
        for name in ["Game", "Background"] {
            collection
                .add_source(scene, Horizontal, name, "image_source", Map::new())
                .unwrap();
        }
        let make = |collection: &mut Collection, replace| {
            collection.create_vertical(scene, replace, |_, source| Seen {
                sizes: [(1920, 1080); 2],
                role: match &source.name[..] {
                    "Background" => Role::Still,
                    "Game" => Role::Other,
                    _ => Role::Camera,
                },
            })
        };
        make(&mut collection, false).unwrap();
        let vertical = &collection.current().vertical.items;
        let rects: Vec<_> = vertical.iter().map(|i| (i.rect.y, i.rect.height)).collect();
        assert_eq!(rects, [(0.0, 960.0), (960.0, 960.0), (0.0, 1920.0)]);
        // Nothing stays empty, so the sides are cut.
        for item in vertical {
            let picture = picture_rect(item.rect, (1920, 1080), item.crop);
            assert!((picture.width - item.rect.width).abs() < 2.0, "{picture:?}");
            assert!(
                (picture.height - item.rect.height).abs() < 2.0,
                "{picture:?}"
            );
            assert_eq!((item.crop.top, item.crop.bottom), (0, 0));
        }
        assert!(collection.current().is_linked(vertical[0].source));

        assert_eq!(make(&mut collection, false), Err(ModelError::NotEmpty));
        make(&mut collection, true).unwrap();
        assert_eq!(collection.current().vertical.items.len(), 3);
    }

    #[test]
    fn small_pictures_stay_whole_in_a_vertical_layout() {
        let mut collection = Collection::default();
        let scene = collection.current().id;
        for name in ["Video", "Page", "Title"] {
            collection
                .add_source(scene, Horizontal, name, "any", Map::new())
                .unwrap();
        }
        let title = collection.current().horizontal.items[2].id;
        let rect = Rect {
            x: 360.0,
            y: 440.0,
            width: 1200.0,
            height: 200.0,
        };
        collection.set_rect(scene, title, rect).unwrap();
        let look = |_: &Item, source: &Source| match &source.name[..] {
            "Title" => Seen {
                sizes: [(600, 100); 2],
                role: Role::Other,
            },
            "Page" => Seen {
                sizes: [(1920, 1080); 2],
                role: Role::Page,
            },
            _ => Seen {
                sizes: [(1920, 1080); 2],
                role: Role::Other,
            },
        };
        collection.create_vertical(scene, false, look).unwrap();
        let [video, page, title] = &collection.current().vertical.items[..] else {
            panic!("three items");
        };
        assert_eq!(video.rect, Rect::full(Vertical));
        assert!(video.crop.left > 600 && video.crop.right > 600);
        assert_eq!(page.crop, Crop::default());
        assert_eq!(title.crop, Crop::default());
        assert_eq!((title.rect.x, title.rect.width), (54.0, 972.0));
        let middle = title.rect.y + title.rect.height / 2.0;
        assert!((middle - 960.0).abs() < 1.0);

        // Without the video, the page is the picture.
        let video = collection.current().horizontal.items[0].id;
        collection.set_visible(scene, video, false).unwrap();
        collection.create_vertical(scene, true, look).unwrap();
        assert_ne!(collection.current().vertical.items[1].crop, Crop::default());
    }

    #[test]
    fn filters_belong_to_one_source() {
        let (mut collection, scene, camera) = with_camera();
        let source = collection.item(scene, camera).unwrap().1.source;
        let key = collection.add_filter(source, "Key", "chroma_key").unwrap();
        let crop = collection.add_filter(source, "Crop", "crop").unwrap();
        collection.move_filter_up(source, crop).unwrap();
        collection.link(scene, camera).unwrap();
        let copy = collection.unlink(scene, camera).unwrap();
        let names = |collection: &Collection, id| -> Vec<String> {
            let filters = &collection.sources()[&id].filters;
            filters.iter().map(|f| f.name.clone()).collect()
        };
        assert_eq!(names(&collection, copy), ["Crop", "Key"]);
        collection.remove_filter(source, key).unwrap();
        assert_eq!(names(&collection, source), ["Crop"]);
        assert_eq!(names(&collection, copy).len(), 2);
        assert!(collection.remove_filter(copy, crop).is_err(), "new IDs");
    }

    #[test]
    fn global_audio_stays_when_scenes_change() {
        let (mut collection, scene, item) = with_camera();
        let mic = collection.add_global_audio("Mic", "mic_input").unwrap();
        collection.remove_item(scene, item).unwrap();
        assert_eq!(collection.sources().len(), 1);
        collection.remove_global_audio(mic).unwrap();
        assert!(collection.sources().is_empty());
        for _ in 0..Collection::MAX_GLOBAL_AUDIO {
            collection.add_global_audio("Mic", "mic_input").unwrap();
        }
        assert_eq!(
            collection.add_global_audio("Mic", "mic_input"),
            Err(ModelError::TooManyGlobalAudio)
        );
    }

    #[test]
    fn repair_fixes_a_damaged_collection() {
        let (mut collection, scene, _) = with_camera();
        collection.sources.clear();
        collection.current = SceneId(77);
        collection.next_id = 0;
        assert!(collection.repair());
        assert_eq!(collection.current().id, scene);
        assert!(collection.current().horizontal.items.is_empty());
        assert_ne!(collection.add_scene("New").unwrap(), scene);

        collection.scenes.clear();
        assert!(!collection.repair());
    }

    #[test]
    fn scenes_show_other_scenes_but_not_themselves() {
        let (mut collection, inner, _) = with_camera();
        let outer = collection.add_scene("Outer").unwrap();
        let item = collection.add_scene_item(outer, Horizontal, inner).unwrap();
        collection.link(outer, item).unwrap();
        for (scene, shown) in [(outer, outer), (inner, outer)] {
            let result = collection.add_scene_item(scene, Vertical, shown);
            assert_eq!(result, Err(ModelError::SceneInItself));
        }

        collection.rename_scene(inner, "Camera only").unwrap();
        let source = collection.item(outer, item).unwrap().1.source;
        assert_eq!(collection.sources()[&source].name, "Camera only");

        collection.remove_scene(inner).unwrap();
        let outer = collection.scene(outer).unwrap();
        assert!(outer.horizontal.items.is_empty() && outer.vertical.items.is_empty());
        assert!(collection.sources().is_empty());
    }

    #[test]
    fn sounds_start_on_the_first_track() {
        let mut collection = Collection::default();
        let mic = collection.add_global_audio("Mic", "mic").unwrap();
        collection.set_track(mic, 2, true).unwrap();
        collection.set_track(mic, Source::TRACKS, true).unwrap();
        assert_eq!(collection.sources()[&mic].tracks, 0b101);
        collection.set_track(mic, 0, false).unwrap();
        assert_eq!(collection.sources()[&mic].tracks, 0b100);
    }

    #[test]
    fn a_scene_can_have_its_own_transition() {
        let mut collection = Collection::default();
        let scene = collection.current().id;
        let cut = Transition {
            kind: Transition::CUT.into(),
            ..Transition::default()
        };
        collection
            .set_scene_transition(scene, Some(cut.clone()))
            .unwrap();
        assert_eq!(*collection.transition_to(collection.current()), cut);
        let endless = Transition {
            duration_ms: 1_000_000,
            ..cut
        };
        assert_eq!(
            collection.set_scene_transition(scene, Some(endless)),
            Err(ModelError::InvalidValue)
        );
        collection.set_scene_transition(scene, None).unwrap();
        let shared = collection.transition().clone();
        assert_eq!(*collection.transition_to(collection.current()), shared);
    }
}
