//! Reads scene collections of OBS Studio into the horizontal layout (ORI-14).

use std::{
    collections::{BTreeMap, HashMap},
    fmt,
};

use serde::Deserialize;
use serde_json::{Map, Value};

use crate::{
    Collection, Crop, Filter, Flip, Item, ItemId, Layout, ModelError, Rect, SceneId, Source,
    SourceId, Transition,
    edit::{Point, rotate},
};

/// Sound that OBS plays in every scene.
const GLOBAL_AUDIO: [&str; 6] = [
    "DesktopAudioDevice1",
    "DesktopAudioDevice2",
    "AuxAudioDevice1",
    "AuxAudioDevice2",
    "AuxAudioDevice3",
    "AuxAudioDevice4",
];

/// The outcome of [`import_obs`].
#[derive(Debug)]
pub struct Import {
    pub collection: Collection,
    /// Items whose place depends on the size of their source, which OBS does not
    /// save. They fill the layout until [`Unplaced::rect`] is known.
    pub unplaced: Vec<Unplaced>,
}

/// An item that is scaled relative to its source.
#[derive(Debug, Clone, PartialEq)]
pub struct Unplaced {
    pub scene: SceneId,
    pub item: ItemId,
    pub source: SourceId,
    crop: Crop,
    rotation: f32,
    position: Point,
    align: u32,
    scale: Point,
}

impl Unplaced {
    /// The place for a source of this size, or `None` for one without a picture.
    pub fn rect(&self, (width, height): (u32, u32)) -> Option<Rect> {
        let width = width.checked_sub(self.crop.left.checked_add(self.crop.right)?)?;
        let height = height.checked_sub(self.crop.top.checked_add(self.crop.bottom)?)?;
        let size = (
            width as f32 * self.scale.0.abs(),
            height as f32 * self.scale.1.abs(),
        );
        let align = flipped_align(self.align, self.scale);
        (size.0 > 0.0 && size.1 > 0.0).then(|| aligned(self.position, size, align, self.rotation))
    }
}

const LEFT: u32 = 1;
const RIGHT: u32 = 2;
const TOP: u32 = 4;
const BOTTOM: u32 = 8;

/// OBS mirrors an item without a box around the point that its alignment names,
/// so it ends up on the other side of that point.
pub fn flipped_align(align: u32, scale: Point) -> u32 {
    let swap = |align: u32, both: u32| match align & both {
        0 => align,
        one => align & !both | both & !one,
    };
    let align = if scale.0 < 0.0 {
        swap(align, LEFT | RIGHT)
    } else {
        align
    };
    if scale.1 < 0.0 {
        swap(align, TOP | BOTTOM)
    } else {
        align
    }
}

/// OBS turns an item around the point that its alignment names, and this app
/// around the middle. `align` is as in `obs-defs.h`.
pub fn aligned(position: Point, (width, height): Point, align: u32, rotation: f32) -> Rect {
    let side = |before, after, size: f32| match (align & before != 0, align & after != 0) {
        (true, _) => size / 2.0,
        (_, true) => -size / 2.0,
        _ => 0.0,
    };
    let to_middle = (side(LEFT, RIGHT, width), side(TOP, BOTTOM, height));
    let to_middle = rotate(to_middle, rotation);
    Rect {
        x: position.0 + to_middle.0 - width / 2.0,
        y: position.1 + to_middle.1 - height / 2.0,
        width,
        height,
    }
}

#[derive(Deserialize)]
struct File {
    sources: Vec<ObsSource>,
    #[serde(default)]
    scene_order: Vec<Named>,
    #[serde(default)]
    current_scene: String,
    #[serde(default)]
    current_transition: String,
    #[serde(default)]
    transition_duration: u32,
    #[serde(default)]
    transitions: Vec<ObsSource>,
    #[serde(default)]
    groups: Vec<ObsSource>,
    #[serde(default)]
    resolution: Vector,
    #[serde(flatten)]
    other: Map<String, Value>,
}

#[derive(Deserialize)]
struct Named {
    name: String,
}

#[derive(Deserialize)]
struct ObsSource {
    #[serde(default)]
    uuid: String,
    #[serde(default)]
    name: String,
    id: String,
    #[serde(default)]
    versioned_id: String,
    #[serde(default)]
    settings: Map<String, Value>,
    #[serde(default = "one")]
    volume: f32,
    #[serde(default)]
    muted: bool,
    #[serde(default = "yes")]
    enabled: bool,
    /// In nanoseconds.
    #[serde(default)]
    sync: i64,
    #[serde(default)]
    monitoring_type: i64,
    #[serde(default = "all_tracks")]
    mixers: u32,
    #[serde(default)]
    filters: Vec<ObsSource>,
    #[serde(default)]
    private_settings: Own,
}

fn all_tracks() -> u32 {
    0xFF
}

#[derive(Deserialize)]
struct ObsItem {
    #[serde(default)]
    name: String,
    #[serde(default)]
    source_uuid: String,
    #[serde(default = "yes")]
    visible: bool,
    #[serde(default)]
    locked: bool,
    #[serde(default)]
    rot: f32,
    #[serde(default)]
    pos: Vector,
    #[serde(default)]
    scale: Vector,
    #[serde(default)]
    align: u32,
    #[serde(default)]
    bounds_type: u32,
    #[serde(default)]
    bounds: Vector,
    #[serde(default)]
    crop_left: i64,
    #[serde(default)]
    crop_top: i64,
    #[serde(default)]
    crop_right: i64,
    #[serde(default)]
    crop_bottom: i64,
    /// The size of the OBS canvas.
    #[serde(default)]
    scale_ref: Vector,
    #[serde(default)]
    show_transition: Own,
    #[serde(default)]
    hide_transition: Own,
}

#[derive(Clone, Copy, Default, Deserialize)]
#[serde(default)]
struct Vector {
    x: f32,
    y: f32,
}

fn one() -> f32 {
    1.0
}

fn yes() -> bool {
    true
}

impl ObsSource {
    fn kind(&self) -> &str {
        if self.versioned_id.is_empty() {
            &self.id
        } else {
            &self.versioned_id
        }
    }

    fn is(&self, uuid: &str, name: &str) -> bool {
        if uuid.is_empty() || self.uuid.is_empty() {
            self.name == name
        } else {
            self.uuid == uuid
        }
    }
}

impl Vector {
    fn is_size(self) -> bool {
        self.x > 0.0 && self.y > 0.0
    }
}

/// Reads the JSON file of an OBS scene collection.
pub fn import_obs(json: &str) -> Result<Import, ImportError> {
    let file: File = serde_json::from_str(json).map_err(|_| ImportError)?;
    let mut order: Vec<&ObsSource> = Vec::new();
    for scene in &file.scene_order {
        order.extend(find_scene(&file, "", &scene.name));
    }
    if order.is_empty() {
        order.extend(file.sources.iter().filter(|source| source.id == "scene"));
    }
    if order.is_empty() {
        return Err(ImportError);
    }

    let mut importer = Importer {
        collection: Collection::without_scenes(),
        known: HashMap::new(),
        scenes: Vec::new(),
        unplaced: Vec::new(),
    };
    // All scenes first, because a scene can show a later one.
    for scene in &order {
        let id = importer.collection.push_scene(&scene.name);
        importer.scenes.push((scene, id));
    }
    let mut current = None;
    for (scene, id) in importer.scenes.clone() {
        importer.scene(&file, scene, id);
        if current.is_none() || scene.name == file.current_scene {
            current = Some(id);
        }
    }
    for source in GLOBAL_AUDIO
        .iter()
        .filter_map(|&key| ObsSource::deserialize(file.other.get(key)?).ok())
    {
        let id = importer.source(&source);
        importer.collection.push_global_audio(id);
    }
    let shared = transition(&file, &file.current_transition, file.transition_duration);
    // These only fail for a time that OBS does not allow either.
    let _ = importer.collection.set_transition(shared);
    for (scene, id) in &importer.scenes {
        let own = &scene.private_settings;
        if let Some(name) = own.transition.as_str().filter(|name| !name.is_empty()) {
            let own = transition(&file, name, own.duration);
            let _ = importer.collection.set_scene_transition(*id, Some(own));
        }
    }
    let mut collection = importer.collection;
    if let Some(scene) = current {
        // The scene was just added.
        let _ = collection.select(scene);
    }
    if let Some(Value::Object(modules)) = file.other.get("modules") {
        collection.plugin_data.clone_from(modules);
    }
    Ok(Import {
        collection,
        unplaced: importer.unplaced,
    })
}

fn obs_items(scene: &ObsSource) -> impl Iterator<Item = ObsItem> + '_ {
    let items = scene.settings.get("items").and_then(Value::as_array);
    let items = items.into_iter().flatten();
    items.filter_map(|item| ObsItem::deserialize(item).ok())
}

fn find_scene<'a>(file: &'a File, uuid: &str, name: &str) -> Option<&'a ObsSource> {
    let mut scenes = file.sources.iter().filter(|source| source.id == "scene");
    scenes.find(|source| source.is(uuid, name))
}

/// The transition that OBS lists under a name.
fn transition(file: &File, name: &str, duration_ms: u32) -> Transition {
    let duration_ms = match duration_ms {
        0 => Transition::default().duration_ms,
        duration => duration,
    };
    // Cut and Fade are part of OBS, so they are not in the list.
    if name == "Cut" {
        return Transition {
            kind: Transition::CUT.into(),
            duration_ms,
            settings: Map::new(),
        };
    }
    let found = file.transitions.iter().find(|entry| entry.name == name);
    match found {
        Some(found) => Transition {
            kind: found.kind().into(),
            duration_ms,
            settings: found.settings.clone(),
        },
        None => Transition {
            duration_ms,
            ..Transition::default()
        },
    }
}

/// How OBS saves a transition of an item or a scene.
#[derive(Default, Deserialize)]
#[serde(default)]
struct Own {
    versioned_id: String,
    /// The settings of an item's transition, or the name of a scene's.
    transition: Value,
    #[serde(alias = "transition_duration")]
    duration: u32,
}

impl Own {
    fn of_item(&self) -> Option<Transition> {
        (!self.versioned_id.is_empty()).then(|| Transition {
            kind: self.versioned_id.clone(),
            duration_ms: match self.duration {
                0 => Transition::default().duration_ms,
                duration => duration,
            },
            settings: self.transition.as_object().cloned().unwrap_or_default(),
        })
    }
}

struct Importer<'a> {
    collection: Collection,
    /// Sources by their place in the file, so that scenes share them.
    known: HashMap<usize, SourceId>,
    scenes: Vec<(&'a ObsSource, SceneId)>,
    unplaced: Vec<Unplaced>,
}

impl<'a> Importer<'a> {
    fn scene(&mut self, file: &File, scene: &ObsSource, id: SceneId) {
        let mut groups = Vec::new();
        let mut placed = Vec::new();
        for item in obs_items(scene) {
            let found = |group: &&ObsSource| group.is(&item.source_uuid, &item.name);
            if let Some(group) = file.groups.iter().find(found) {
                groups.push((item, group));
                continue;
            }
            if let Some(nested) = find_scene(file, &item.source_uuid, &item.name) {
                self.nested(id, nested, &item, file.resolution);
                continue;
            }
            // OBS also saves the sources of a group as ordinary items, at the
            // right place.
            let mut sources = file.sources.iter();
            let Some(index) = sources.position(|s| s.is(&item.source_uuid, &item.name)) else {
                continue;
            };
            let source = match self.known.get(&index) {
                Some(&known) => known,
                None => self.source(&file.sources[index]),
            };
            self.known.insert(index, source);
            let added = self.collection.add_item(id, Layout::Horizontal, source);
            self.place(id, added, &item, file.resolution, false);
            placed.extend(added.map(|added| (item, added)));
        }
        for (item, group) in groups {
            let members: Vec<_> = obs_items(group)
                .filter_map(|member| {
                    let mut placed = placed.iter();
                    let found = placed.find(|(item, _)| {
                        item.source_uuid == member.source_uuid && item.name == member.name
                    });
                    Some(found?.1)
                })
                .collect();
            self.bundle(id, &item, &members);
        }
    }

    fn bundle(&mut self, scene: SceneId, item: &ObsItem, members: &[ItemId]) {
        let Some((&first, others)) = members.split_first() else {
            return;
        };
        let made = self.collection.make_bundle(scene, first, &item.name);
        // Refused for an empty name.
        let made = made.or_else(|_| self.collection.make_bundle(scene, first, "Group"));
        let Ok(bundle) = made else { return };
        // These only fail for items that do not exist.
        for &member in others {
            let _ = self.collection.join_bundle(scene, member, bundle);
        }
        let _ = self.collection.set_visible(scene, bundle, item.visible);
        let _ = self.collection.set_locked(scene, bundle, item.locked);
    }

    fn nested(&mut self, scene: SceneId, nested: &ObsSource, item: &ObsItem, resolution: Vector) {
        let mut scenes = self.scenes.iter();
        // Not in the list if the scene order of the file leaves it out.
        if let Some(&(_, shown)) = scenes.find(|(known, _)| std::ptr::eq(*known, nested)) {
            let layout = Layout::Horizontal;
            let added = self.collection.add_scene_item(scene, layout, shown);
            self.place(scene, added, item, resolution, true);
        }
    }

    fn source(&mut self, source: &ObsSource) -> SourceId {
        let filters = source.filters.iter().map(|filter| {
            let id = self.collection.new_filter_id();
            Filter {
                id,
                name: filter.name.clone(),
                kind: filter.kind().into(),
                settings: filter.settings.clone(),
                enabled: filter.enabled,
            }
        });
        let filters = filters.collect();
        self.collection.push_source(Source {
            name: source.name.clone(),
            kind: source.kind().into(),
            scene: None,
            settings: source.settings.clone(),
            // This app does not make sound louder than it is.
            volume: source.volume.clamp(0.0, 1.0),
            muted: source.muted,
            filters,
            sync_offset_ms: (source.sync / 1_000_000).clamp(-950, 20_000) as i32,
            monitored: source.monitoring_type != 0,
            // OBS puts everything on all tracks until the user chooses.
            tracks: match source.mixers {
                mixers if mixers == all_tracks() => 1,
                mixers => (mixers & 0x3F) as u8,
            },
            hotkeys: BTreeMap::new(),
        })
    }

    /// Places a new item. A scene has the size of the canvas in OBS.
    fn place(
        &mut self,
        scene: SceneId,
        added: Result<ItemId, ModelError>,
        item: &ObsItem,
        resolution: Vector,
        is_scene: bool,
    ) {
        // Refused for a scene that shows itself, which OBS does not allow either.
        let Ok(id) = added else {
            return;
        };
        let layout = Layout::Horizontal;
        let (width, height) = layout.canvas_size();
        let (width, height) = (width as f32, height as f32);
        let canvas = [item.scale_ref, resolution]
            .into_iter()
            .find(|size| size.is_size())
            .unwrap_or(Vector {
                x: width,
                y: height,
            });
        let scene_size = if resolution.is_size() {
            resolution
        } else {
            canvas
        };
        let size = is_scene.then_some(scene_size);
        // Fits other canvas sizes and shapes into the middle.
        let factor = (width / canvas.x).min(height / canvas.y);
        let position = (
            item.pos.x * factor + (width - canvas.x * factor) / 2.0,
            item.pos.y * factor + (height - canvas.y * factor) / 2.0,
        );
        let side = |pixels: i64| u32::try_from(pixels).unwrap_or(0);
        let crop = Crop {
            left: side(item.crop_left),
            top: side(item.crop_top),
            right: side(item.crop_right),
            bottom: side(item.crop_bottom),
        };
        let has_box = item.bounds_type != 0 && item.bounds.is_size();
        if has_box {
            let size = (item.bounds.x * factor, item.bounds.y * factor);
            let rect = aligned(position, size, item.align, item.rot);
            // Refuses only broken numbers; the item then fills the layout.
            let _ = self.collection.set_rect(scene, id, rect);
        } else if let Ok((_, &Item { source, .. })) = self.collection.item(scene, id) {
            let unplaced = Unplaced {
                scene,
                item: id,
                source,
                crop,
                rotation: item.rot,
                position,
                align: item.align,
                scale: (item.scale.x * factor, item.scale.y * factor),
            };
            let rect = size.and_then(|size| unplaced.rect((size.x as u32, size.y as u32)));
            match rect {
                Some(rect) => {
                    let _ = self.collection.set_rect(scene, id, rect);
                }
                None => self.unplaced.push(unplaced),
            }
        }
        // Scenes have the size of this app's canvas, not of the one in OBS.
        let ratio = size.map_or(1.0, |size| width / size.x);
        let side = |pixels: u32| (pixels as f32 * ratio).round() as u32;
        let crop = Crop {
            left: side(crop.left),
            top: side(crop.top),
            right: side(crop.right),
            bottom: side(crop.bottom),
        };
        // These only fail for items that do not exist, or broken numbers.
        let _ = self.collection.set_crop(scene, id, crop);
        let _ = self.collection.set_rotation(scene, id, item.rot);
        let flip = Flip {
            across: item.scale.x < 0.0,
            down: item.scale.y < 0.0,
        };
        let _ = self.collection.set_flip(scene, id, flip);
        let _ = self.collection.set_visible(scene, id, item.visible);
        let _ = self.collection.set_locked(scene, id, item.locked);
        for (show, own) in [
            (true, &item.show_transition),
            (false, &item.hide_transition),
        ] {
            let own = own.of_item();
            let _ = self.collection.set_item_transition(scene, id, show, own);
        }
    }
}

/// The file is not a scene collection of OBS Studio.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImportError;

impl fmt::Display for ImportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(
            "This file is not a scene collection from OBS Studio. In OBS, choose Scene \
             Collection, then Export, and open that file.",
        )
    }
}

impl std::error::Error for ImportError {}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn item(name: &str, more: Value) -> Value {
        let mut item = json!({
            "name": name, "align": 5, "pos": {"x": 0.0, "y": 0.0}, "scale": {"x": 1.0, "y": 1.0},
            "scale_ref": {"x": 1280.0, "y": 720.0},
        });
        let more = more.as_object().unwrap().clone();
        item.as_object_mut().unwrap().extend(more);
        item
    }

    fn sample() -> Import {
        let file = json!({
            "name": "Mine",
            "current_scene": "Game",
            "scene_order": [{"name": "Start"}, {"name": "Game"}],
            "current_transition": "Wipe",
            "transition_duration": 500,
            "transitions": [{"name": "Wipe", "id": "wipe_transition", "settings": {"a": 1}}],
            "AuxAudioDevice1": {"name": "Mic", "id": "mic", "volume": 0.5, "muted": true},
            "groups": [{"name": "Group", "uuid": "g", "id": "group", "settings": {"items": [
                {"name": "Camera", "source_uuid": "c"},
            ]}}],
            "modules": {"scripts-tool": [{"path": "clock.lua"}]},
            "sources": [
                {"name": "Game", "uuid": "s2", "id": "scene", "settings": {"items": [
                    item("Camera", json!({"source_uuid": "c", "rot": 90.0, "pos": {"x": 640.0, "y": 0.0},
                        "scale": {"x": 1.0, "y": -1.0}})),
                    item("Group", json!({"source_uuid": "g", "visible": false})),
                    item("Start", json!({"source_uuid": "s1"})),
                ]}},
                {"name": "Start", "uuid": "s1", "id": "scene",
                 "private_settings": {"transition": "Cut", "transition_duration": 100}, "settings": {"items": [
                    item("Camera", json!({
                        "source_uuid": "c", "bounds_type": 2, "bounds": {"x": 640.0, "y": 360.0},
                        "pos": {"x": 1280.0, "y": 720.0}, "align": 10, "visible": false,
                        "locked": true, "crop_left": 8,
                        "show_transition": {"duration": 0},
                        "hide_transition": {"id": "slide", "versioned_id": "slide",
                            "transition": {"direction": "up"}, "duration": 700},
                    })),
                ]}},
                {"name": "Camera", "uuid": "c", "id": "cam", "versioned_id": "cam_v2",
                 "settings": {"device": "x"}, "sync": 20_000_000,
                 "filters": [{"name": "Key", "id": "key", "enabled": false}]},
            ],
        });
        import_obs(&file.to_string()).unwrap()
    }

    #[test]
    fn fills_the_horizontal_layout() {
        let Import { collection, .. } = sample();
        let names: Vec<_> = collection.scenes().iter().map(|s| &s.name[..]).collect();
        assert_eq!(names, ["Start", "Game"]);
        assert_eq!(collection.current().name, "Game");
        assert!(collection.current().vertical.items.is_empty());
        // Made for 1280x720, so it fills this layout too.
        let nested = &collection.current().horizontal.items[1];
        let start = collection.scenes()[0].id;
        assert_eq!(collection.sources()[&nested.source].scene, Some(start));
        assert_eq!(nested.rect, Rect::full(Layout::Horizontal));

        let item = &collection.scenes()[0].horizontal.items[0];
        assert_eq!(
            item.rect,
            Rect {
                x: 960.0,
                y: 540.0,
                width: 960.0,
                height: 540.0
            }
        );
        assert!(!item.visible && item.locked);
        assert_eq!(item.crop.left, 8);

        let group = &collection.current().horizontal;
        let other = &group.items[0];
        assert_eq!(group.bundles[0].name, "Group");
        assert_eq!(group.bundles.len(), 1);
        assert!(other.visible && !group.is_shown(other));
        assert!(other.flip.down && !other.flip.across);
        assert_eq!(item.source, other.source, "scenes share the camera");
        let camera = &collection.sources()[&item.source];
        assert_eq!((&camera.kind[..], camera.sync_offset_ms), ("cam_v2", 20));
        assert!(!camera.filters[0].enabled);

        let mic = &collection.sources()[&collection.global_audio()[0]];
        assert_eq!((mic.volume, mic.muted), (0.5, true));
        assert_eq!(collection.transition().kind, "wipe_transition");
        assert_eq!(collection.transition().duration_ms, 500);
        let own = collection.scenes()[0].transition.as_ref().unwrap();
        assert_eq!((&own.kind[..], own.duration_ms), (Transition::CUT, 100));
        assert_eq!(collection.current().transition, None);
        assert_eq!(item.appear, None);
        let vanish = item.vanish.as_ref().unwrap();
        assert_eq!((&vanish.kind[..], vanish.duration_ms), ("slide", 700));
        assert_eq!(vanish.settings["direction"], "up");
    }

    #[test]
    fn keeps_the_data_of_plugins() {
        let data = sample().collection.plugin_data;
        assert_eq!(data["scripts-tool"][0]["path"], "clock.lua");
    }

    #[test]
    fn places_scaled_items_when_their_size_is_known() {
        let import = sample();
        let [item] = &import.unplaced[..] else {
            panic!("one item has no box")
        };
        assert_eq!(item.rect((0, 0)), None);
        // It is above the point 960,0 of this app's canvas, because it is flipped,
        // and turns around it.
        let rect = item.rect((400, 200)).unwrap();
        let near = |a: f32, b: f32| (a - b).abs() < 0.01;
        assert!(near(rect.x, 960.0 + 150.0 - 300.0) && near(rect.y, 300.0 - 150.0));
        assert_eq!((rect.width, rect.height), (600.0, 300.0));
    }

    #[test]
    fn refuses_other_files() {
        assert!(import_obs("{}").is_err());
        assert!(import_obs(r#"{"sources": []}"#).is_err());
        assert!(import_obs("not json").is_err());
    }
}
