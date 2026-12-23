use std::collections::{BTreeMap, BTreeSet, btree_map::Entry};

use obs::{Canvas, Data, Meter, Obs, Placement, Show};
use serde_json::{Map, Value};
use twinframe_core::{
    Collection, Filter, FilterId, Group, Item, ItemId, Layout, Scene, SceneId, Source, SourceId,
    Transition,
};

/// Something that a plugin changed in `libobs` itself.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum OutsideChange {
    Visible(SceneId, ItemId, bool),
    Muted(SourceId, bool),
    Volume(SourceId, f32),
}

/// The `libobs` objects for a scene collection, with the values they were given.
#[derive(Debug, Default)]
pub(crate) struct Scenes {
    // Scenes drop before the sources that they show.
    scenes: BTreeMap<SceneId, LiveScene>,
    global_audio: Vec<SourceId>,
    sources: BTreeMap<SourceId, LiveSource>,
    /// One for each canvas; `None` for a cut or a missing plugin.
    transition: Option<LiveTransition>,
    silent: BTreeSet<SourceId>,
    shown: Option<SceneId>,
}

#[derive(Debug)]
struct LiveTransition {
    kind: String,
    settings: Map<String, Value>,
    sources: [obs::Source; 2],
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
    /// Muted by a push-to-talk key.
    silent: bool,
    filters: Vec<LiveFilter>,
    source: obs::Source,
}

#[derive(Debug)]
struct LiveFilter {
    model: Filter,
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

    /// The first track and all others that have sound, one bit each.
    pub(crate) fn tracks(&self) -> u8 {
        let sounds = self.sources.values().filter(|live| live.source.has_audio());
        sounds.fold(1, |tracks, live| tracks | live.model.tracks)
    }

    pub(crate) fn apply(&mut self, core: &Obs, canvases: &[Canvas; 2], model: &Collection) {
        self.apply_sources(core, model);
        // All scenes first, because a scene can show a later one.
        for scene in model.scenes() {
            if let Entry::Vacant(entry) = self.scenes.entry(scene.id)
                && let Some(live) = LiveScene::new(canvases, scene)
            {
                entry.insert(live);
            }
        }
        for scene in model.scenes() {
            // Taken out while it changes. It never shows itself.
            if let Some(mut live) = self.scenes.remove(&scene.id) {
                live.apply(scene, model, self);
                self.scenes.insert(scene.id, live);
            }
        }

        self.apply_transition(core, model.transition());
        let current = model.current().id;
        if self.shown != Some(current) {
            let duration = model.transition().duration_ms;
            let show = Layout::ALL.map(|layout| Show {
                canvas: &canvases[layout as usize],
                scene: self.scene(current, layout),
                // The first scene appears at once.
                transition: self
                    .transition
                    .as_ref()
                    .filter(|_| self.shown.is_some())
                    .map(|live| (&live.sources[layout as usize], duration)),
            });
            core.show_together(&show);
            self.shown = Some(current);
        }
        self.apply_global_audio(core, model);

        // Removed last, so that the new scene is already chosen.
        self.scenes.retain(|id, _| model.scene(*id).is_ok());
        self.sources
            .retain(|id, _| model.sources().contains_key(id));
    }

    pub(crate) fn take_outside_changes(&mut self) -> Vec<OutsideChange> {
        let mut changes = Vec::new();
        for (&scene, live) in &mut self.scenes {
            for item in live.groups.iter_mut().flat_map(|group| &mut group.items) {
                let visible = item.item.is_visible();
                if item.visible != visible {
                    item.visible = visible;
                    changes.push(OutsideChange::Visible(scene, item.id, visible));
                }
            }
        }
        for (&id, live) in &mut self.sources {
            let (muted, volume) = (live.source.is_muted(), live.source.volume());
            // A push-to-talk key decides while it silences the source.
            if live.model.muted != muted && !live.silent {
                live.model.muted = muted;
                changes.push(OutsideChange::Muted(id, muted));
            }
            if live.model.volume != volume {
                live.model.volume = volume;
                changes.push(OutsideChange::Volume(id, volume));
            }
        }
        changes
    }

    /// The first of the two transitions, for its properties.
    pub(crate) fn transition(&self) -> Option<&obs::Source> {
        self.transition.as_ref().map(|live| &live.sources[0])
    }

    pub(crate) fn set_silent(&mut self, silent: BTreeSet<SourceId>) {
        for (id, live) in &mut self.sources {
            live.set_silent(silent.contains(id));
        }
        self.silent = silent;
    }

    pub(crate) fn filter(&self, source: SourceId, filter: FilterId) -> Option<&obs::Source> {
        let mut filters = self.sources.get(&source)?.filters.iter();
        filters
            .find(|live| live.model.id == filter)
            .map(|live| &live.source)
    }

    fn apply_transition(&mut self, core: &Obs, model: &Transition) {
        if model.kind == Transition::CUT {
            self.transition = None;
            return;
        }
        match &mut self.transition {
            Some(live) if live.kind == model.kind => {
                if live.settings != model.settings {
                    for source in &live.sources {
                        source.reset(&data(&model.settings));
                    }
                    live.settings.clone_from(&model.settings);
                }
            }
            _ => {
                let new = |name| {
                    obs::Source::new_private(core, &model.kind, name, &data(&model.settings))
                };
                self.transition =
                    new("Horizontal")
                        .zip(new("Vertical"))
                        .map(|(horizontal, vertical)| LiveTransition {
                            kind: model.kind.clone(),
                            settings: model.settings.clone(),
                            sources: [horizontal, vertical],
                        });
            }
        }
    }

    pub(crate) fn clear(&mut self, core: &Obs, canvases: &[Canvas; 2]) {
        core.show_together(&canvases.each_ref().map(|canvas| Show {
            canvas,
            scene: None,
            transition: None,
        }));
        for channel in 1..=Collection::MAX_GLOBAL_AUDIO as u32 {
            core.set_global_audio(channel, None);
        }
        *self = Self::default();
    }

    fn apply_sources(&mut self, core: &Obs, model: &Collection) {
        for (&id, source) in model.sources() {
            if source.scene.is_some() {
                // Shows the scene itself.
            } else if let Some(live) = self.sources.get_mut(&id) {
                live.apply(core, source);
            } else if let Some(live) = LiveSource::new(core, source, self.silent.contains(&id)) {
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
    fn new(core: &Obs, model: &Source, silent: bool) -> Option<Self> {
        let source = obs::Source::new(core, &model.kind, &model.name, &data(&model.settings))?;
        source.set_volume(model.volume);
        source.set_muted(model.muted || silent);
        source.set_sync_offset(model.sync_offset_ms);
        source.set_monitored(model.monitored);
        source.set_tracks(model.tracks);
        Some(Self {
            model: model.clone(),
            silent,
            filters: live_filters(core, &source, &model.filters),
            meter: source
                .has_audio()
                .then(|| Meter::new(core, &source))
                .flatten(),
            source,
        })
    }

    fn apply(&mut self, core: &Obs, model: &Source) {
        if self.model == *model {
            return;
        }
        if self.model.name != model.name {
            self.source.set_name(&model.name);
        }
        if self.model.settings != model.settings {
            self.source.reset(&data(&model.settings));
        }
        if self.model.volume != model.volume {
            self.source.set_volume(model.volume);
        }
        if self.model.muted != model.muted {
            self.source.set_muted(model.muted || self.silent);
        }
        if self.model.sync_offset_ms != model.sync_offset_ms {
            self.source.set_sync_offset(model.sync_offset_ms);
        }
        if self.model.monitored != model.monitored {
            self.source.set_monitored(model.monitored);
        }
        if self.model.tracks != model.tracks {
            self.source.set_tracks(model.tracks);
        }
        if self.model.filters != model.filters {
            self.apply_filters(core, &model.filters);
        }
        self.model = model.clone();
    }
}

impl LiveSource {
    fn set_silent(&mut self, silent: bool) {
        if self.silent != silent {
            self.source.set_muted(self.model.muted || silent);
            self.silent = silent;
        }
    }

    fn apply_filters(&mut self, core: &Obs, model: &[Filter]) {
        let identity = |filter: &Filter| (filter.id, filter.kind.clone());
        let same_list = self.filters.len() == model.len()
            && self
                .filters
                .iter()
                .zip(model)
                .all(|(live, model)| identity(&live.model) == identity(model));
        if !same_list {
            // Filters are few and quick to make, so the list starts again.
            for live in self.filters.drain(..) {
                self.source.remove_filter(&live.source);
            }
            self.filters = live_filters(core, &self.source, model);
            return;
        }
        for (live, model) in self.filters.iter_mut().zip(model) {
            if live.model.settings != model.settings {
                live.source.reset(&data(&model.settings));
            }
            if live.model.enabled != model.enabled {
                live.source.set_enabled(model.enabled);
            }
            live.model = model.clone();
        }
    }
}

/// Leaves out filters whose plugin is missing; the model keeps them.
fn live_filters(core: &Obs, source: &obs::Source, model: &[Filter]) -> Vec<LiveFilter> {
    model
        .iter()
        .filter_map(|model| {
            let filter =
                obs::Source::new_private(core, &model.kind, &model.name, &data(&model.settings))?;
            filter.set_enabled(model.enabled);
            source.add_filter(&filter);
            Some(LiveFilter {
                model: model.clone(),
                source: filter,
            })
        })
        .collect()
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

    fn apply(&mut self, model: &Scene, collection: &Collection, live: &Scenes) {
        for layout in Layout::ALL {
            let group = &mut self.groups[layout as usize];
            if self.name != model.name {
                group.scene.set_name(&model.name);
            }
            group.apply(model.group(layout), |scene, item| {
                match collection.sources().get(&item.source)?.scene {
                    Some(shown) => scene.add_scene(live.scene(shown, layout)?),
                    None => scene.add(live.source(item.source)?),
                }
            });
        }
        self.name.clone_from(&model.name);
    }
}

impl LiveGroup {
    /// `add` puts the source of a new item into the scene.
    fn apply(&mut self, model: &Group, add: impl Fn(&obs::Scene, &Item) -> Option<obs::Item>) {
        let mut before: Vec<_> = std::mem::take(&mut self.items);
        let old_order: Vec<_> = before.iter().map(|live| live.id).collect();
        for item in &model.items {
            let visible = model.is_shown(item);
            let known = before
                .iter()
                .position(|live| live.id == item.id && live.source == item.source);
            let live = match known {
                Some(index) => {
                    let mut live = before.swap_remove(index);
                    live.apply(item, visible);
                    Some(live)
                }
                None => add(&self.scene, item).map(|live| LiveItem::new(live, item, visible)),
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
    fn new(item: obs::Item, model: &Item, visible: bool) -> Self {
        let placement = placement(model);
        item.place(&placement);
        item.set_visible(visible);
        Self {
            id: model.id,
            source: model.source,
            placement,
            visible,
            item,
        }
    }

    fn apply(&mut self, model: &Item, visible: bool) {
        let placement = placement(model);
        if self.placement != placement {
            self.item.place(&placement);
            self.placement = placement;
        }
        if self.visible != visible {
            self.item.set_visible(visible);
            self.visible = visible;
        }
    }
}

fn placement(item: &Item) -> Placement {
    let (rect, crop) = (item.rect, item.crop);
    Placement {
        rect: [rect.x, rect.y, rect.width, rect.height],
        rotation: item.rotation,
        crop: [crop.left, crop.top, crop.right, crop.bottom],
        flip: [item.flip.across, item.flip.down],
    }
}

fn data(settings: &Map<String, Value>) -> Data {
    serde_json::to_string(settings)
        .ok()
        .and_then(|json| Data::from_json(&json))
        .unwrap_or_default()
}
