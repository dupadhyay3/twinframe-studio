use std::collections::{BTreeMap, btree_map::Entry};

use obs::{Canvas, Data, Meter, Obs, Placement};
use twinframe_core::{Collection, Item, ItemId, Layout, Scene, SceneId, Source, SourceId};

/// The `libobs` objects for a scene collection, with the values they were given.
#[derive(Debug, Default)]
pub(crate) struct Scenes {
    // Scenes drop before the sources that they show.
    scenes: BTreeMap<SceneId, LiveScene>,
    global_audio: Vec<SourceId>,
    sources: BTreeMap<SourceId, LiveSource>,
    shown: Option<SceneId>,
}

#[derive(Debug)]
struct LiveScene {
    name: String,
    groups: [LiveGroup; 2],
}

#[derive(Debug)]
struct LiveGroup {
    /// From back to front, like the model.
    items: Vec<LiveItem>,
    scene: obs::Scene,
}

#[derive(Debug)]
struct LiveItem {
    id: ItemId,
    source: SourceId,
    placement: Placement,
    visible: bool,
    item: obs::Item,
}

#[derive(Debug)]
struct LiveSource {
    model: Source,
    meter: Option<Meter>,
    source: obs::Source,
}

impl Scenes {
    pub(crate) fn source(&self, id: SourceId) -> Option<&obs::Source> {
        self.sources.get(&id).map(|live| &live.source)
    }

    pub(crate) fn scene(&self, id: SceneId, layout: Layout) -> Option<&obs::Scene> {
        self.scenes
            .get(&id)
            .map(|live| &live.groups[layout as usize].scene)
    }

    pub(crate) fn take_levels(&self) -> impl Iterator<Item = (SourceId, f32)> + '_ {
        self.sources
            .iter()
            .filter_map(|(&id, live)| Some((id, live.meter.as_ref()?.take_peak())))
    }

    pub(crate) fn apply(&mut self, core: &Obs, canvases: &[Canvas; 2], model: &Collection) {
        self.apply_sources(core, model);
        for scene in model.scenes() {
            let live = match self.scenes.entry(scene.id) {
                Entry::Occupied(entry) => entry.into_mut(),
                Entry::Vacant(entry) => match LiveScene::new(canvases, scene) {
                    Some(live) => entry.insert(live),
                    None => continue,
                },
            };
            live.apply(scene, &self.sources);
        }

        let current = model.current().id;
        if self.shown != Some(current) {
            let [horizontal, vertical] = canvases;
            core.show_together(&[
                (horizontal, self.scene(current, Layout::Horizontal)),
                (vertical, self.scene(current, Layout::Vertical)),
            ]);
            self.shown = Some(current);
        }
        self.apply_global_audio(core, model);

        // Removed last, so that the new scene is already chosen.
        self.scenes.retain(|id, _| model.scene(*id).is_ok());
        self.sources
            .retain(|id, _| model.sources().contains_key(id));
    }

    pub(crate) fn clear(&mut self, core: &Obs, [horizontal, vertical]: &[Canvas; 2]) {
        core.show_together(&[(horizontal, None), (vertical, None)]);
        for channel in 1..=Collection::MAX_GLOBAL_AUDIO as u32 {
            core.set_global_audio(channel, None);
        }
        *self = Self::default();
    }

    fn apply_sources(&mut self, core: &Obs, model: &Collection) {
        for (&id, source) in model.sources() {
            if let Some(live) = self.sources.get_mut(&id) {
                live.apply(source);
            } else if let Some(live) = LiveSource::new(core, source) {
                self.sources.insert(id, live);
            }
        }
    }

    fn apply_global_audio(&mut self, core: &Obs, model: &Collection) {
        if self.global_audio == model.global_audio() {
            return;
        }
        for index in 0..Collection::MAX_GLOBAL_AUDIO {
            let source = model.global_audio().get(index);
            core.set_global_audio(index as u32 + 1, source.and_then(|&id| self.source(id)));
        }
        self.global_audio = model.global_audio().to_vec();
    }
}

impl LiveSource {
    /// Returns `None` if the plugin of this source is missing. The model keeps
    /// the source, so it works again when the plugin is back.
    fn new(core: &Obs, model: &Source) -> Option<Self> {
        let source = obs::Source::new(core, &model.kind, &model.name, &data(model))?;
        source.set_volume(model.volume);
        source.set_muted(model.muted);
        Some(Self {
            model: model.clone(),
            meter: source
                .has_audio()
                .then(|| Meter::new(core, &source))
                .flatten(),
            source,
        })
    }

    fn apply(&mut self, model: &Source) {
        if self.model == *model {
            return;
        }
        if self.model.name != model.name {
            self.source.set_name(&model.name);
        }
        if self.model.settings != model.settings {
            self.source.reset(&data(model));
        }
        if self.model.volume != model.volume {
            self.source.set_volume(model.volume);
        }
        if self.model.muted != model.muted {
            self.source.set_muted(model.muted);
        }
        self.model = model.clone();
    }
}

impl LiveScene {
    fn new(canvases: &[Canvas; 2], model: &Scene) -> Option<Self> {
        let group = |layout: Layout| {
            Some(LiveGroup {
                items: Vec::new(),
                scene: canvases[layout as usize].new_scene(&model.name)?,
            })
        };
        Some(Self {
            name: model.name.clone(),
            groups: [group(Layout::Horizontal)?, group(Layout::Vertical)?],
        })
    }

    fn apply(&mut self, model: &Scene, sources: &BTreeMap<SourceId, LiveSource>) {
        for layout in Layout::ALL {
            let group = &mut self.groups[layout as usize];
            if self.name != model.name {
                group.scene.set_name(&model.name);
            }
            group.apply(&model.group(layout).items, sources);
        }
        self.name.clone_from(&model.name);
    }
}

impl LiveGroup {
    fn apply(&mut self, model: &[Item], sources: &BTreeMap<SourceId, LiveSource>) {
        let mut before: Vec<_> = self.items.drain(..).collect();
        let old_order: Vec<_> = before.iter().map(|live| live.id).collect();
        for item in model {
            let known = before
                .iter()
                .position(|live| live.id == item.id && live.source == item.source);
            let live = match known {
                Some(index) => {
                    let mut live = before.swap_remove(index);
                    live.apply(item);
                    Some(live)
                }
                None => sources
                    .get(&item.source)
                    .and_then(|source| LiveItem::new(&self.scene, item, &source.source)),
            };
            self.items.extend(live);
        }
        drop(before);
        if !self.items.iter().map(|live| live.id).eq(old_order) {
            for (index, live) in self.items.iter().enumerate() {
                live.item.set_position(index);
            }
        }
    }
}

impl LiveItem {
    fn new(scene: &obs::Scene, model: &Item, source: &obs::Source) -> Option<Self> {
        let item = scene.add(source)?;
        let placement = placement(model);
        item.place(&placement);
        item.set_visible(model.visible);
        Some(Self {
            id: model.id,
            source: model.source,
            placement,
            visible: model.visible,
            item,
        })
    }

    fn apply(&mut self, model: &Item) {
        let placement = placement(model);
        if self.placement != placement {
            self.item.place(&placement);
            self.placement = placement;
        }
        if self.visible != model.visible {
            self.item.set_visible(model.visible);
            self.visible = model.visible;
        }
    }
}

fn placement(item: &Item) -> Placement {
    let (rect, crop) = (item.rect, item.crop);
    Placement {
        rect: [rect.x, rect.y, rect.width, rect.height],
        rotation: item.rotation,
        crop: [crop.left, crop.top, crop.right, crop.bottom],
    }
}

fn data(source: &Source) -> Data {
    serde_json::to_string(&source.settings)
        .ok()
        .and_then(|json| Data::from_json(&json))
        .unwrap_or_default()
}
