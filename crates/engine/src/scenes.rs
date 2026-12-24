mod outside;

use std::{
    collections::{BTreeMap, BTreeSet, btree_map::Entry},
    time::{Duration, Instant},
};

use obs::{Canvas, Data, Meter, Obs, Placement, Show, Transform};
use serde_json::{Map, Value};
use twinframe_core::{
    Collection, Crop, Filter, FilterId, Flip, Group, Item, ItemId, Layout, Place, Scene, SceneId,
    Source, SourceId, Transition, aligned, flipped_align,
};

const LONGEST_TRANSITION: Duration = Duration::from_secs(21);

/// Something that a plugin changed in `libobs` itself.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum OutsideChange {
    Visible(SceneId, ItemId, bool),
    Muted(SourceId, bool),
    Volume(SourceId, f32),
    Placed(SceneId, ItemId, Place),
    /// How many milliseconds later a sound plays.
    Offset(SourceId, i32),
    FilterEnabled(SourceId, FilterId, bool),
}

/// Settings that a plugin gave to a source, or to one of its filters.
#[derive(Debug, Clone, PartialEq)]
pub struct OutsideSettings {
    pub source: SourceId,
    pub filter: Option<FilterId>,
    pub settings: Map<String, Value>,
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
    /// What is on air instead of the current scene (VID-04).
    held: Option<Held>,
    /// How many scenes were held so far.
    held_count: u64,
    /// The one before, which a transition can still show until this time.
    before: Option<(LiveScene, Instant)>,
    shown: Option<Shown>,
}

/// A copy of a scene that does not follow its changes. Its sources do.
#[derive(Debug)]
struct Held {
    number: u64,
    model: Scene,
    live: Option<LiveScene>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shown {
    Scene(SceneId),
    Held(u64),
}

#[derive(Debug)]
struct LiveTransition {
    kind: String,
    settings: Map<String, Value>,
    sources: [obs::Source; 2],
}

#[derive(Debug)]
struct LiveScene {
    /// As in the model.
    name: String,
    groups: [LiveGroup; 2],
}

#[derive(Debug)]
struct LiveGroup {
    /// From back to front, like the model.
    items: Vec<LiveItem>,
    /// As in `libobs`, which adds a number to a name that is taken.
    name: String,
    scene: obs::Scene,
}

#[derive(Debug)]
struct LiveItem {
    id: ItemId,
    source: SourceId,
    placement: Placement,
    /// The same, as `libobs` returns it.
    transform: Transform,
    visible: bool,
    /// How it appears and vanishes. The item keeps them too.
    transitions: [Option<Transition>; 2],
    item: obs::Item,
}

#[derive(Debug)]
struct LiveSource {
    model: Source,
    /// As in `libobs`, which adds a number to a name that is taken.
    name: String,
    /// The settings after the last change of this app. Some plugins add their
    /// own to those of the model.
    settings: Map<String, Value>,
    meter: Option<Meter>,
    /// Muted by a push-to-talk key.
    silent: bool,
    filters: Vec<LiveFilter>,
    source: obs::Source,
}

#[derive(Debug)]
struct LiveFilter {
    model: Filter,
    /// As in [`LiveSource`].
    settings: Map<String, Value>,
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
                live.apply(core, scene, model, self);
                self.scenes.insert(scene.id, live);
            }
        }

        if let Some(mut held) = self.held.take() {
            if held.live.is_none() {
                held.live = LiveScene::new(canvases, &held.model);
                if let Some(live) = &mut held.live {
                    live.apply(core, &held.model, model, self);
                }
            }
            self.held = Some(held);
        }
        let current = match &self.held {
            Some(held) => Shown::Held(held.number),
            None => Shown::Scene(model.current().id),
        };
        let on_air = self
            .held
            .as_ref()
            .map_or(model.current(), |held| &held.model);
        let transition = model.transition_to(on_air).clone();
        let is_replaced = self.apply_transition(core, &transition);
        if self.shown != Some(current) || is_replaced {
            let scene = |layout: Layout| match &self.held {
                Some(held) => Some(&held.live.as_ref()?.groups[layout as usize].scene),
                None => self.scene(model.current().id, layout),
            };
            let duration = transition.duration_ms;
            let show = Layout::ALL.map(|layout| Show {
                canvas: &canvases[layout as usize],
                scene: scene(layout),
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
        let now = Instant::now();
        if self.before.as_ref().is_some_and(|(_, until)| *until < now) {
            self.before = None;
        }
        self.scenes.retain(|id, _| model.scene(*id).is_ok());
        self.sources
            .retain(|id, _| model.sources().contains_key(id));
    }

    /// Keeps a copy of a scene on air from the next [`Self::apply`] on, or shows
    /// the current scene again.
    pub(crate) fn hold(&mut self, scene: Option<Scene>) {
        if let Some(live) = self.held.take().and_then(|held| held.live) {
            self.before = Some((live, Instant::now() + LONGEST_TRANSITION));
        }
        self.held_count += 1;
        let number = self.held_count;
        self.held = scene.map(|scene| Held {
            number,
            model: Scene {
                // Names are unique in `libobs`.
                name: format!("{} (on air {number})", scene.name),
                ..scene
            },
            live: None,
        });
    }

    pub(crate) fn take_outside_changes(&mut self) -> Vec<OutsideChange> {
        let mut changes = Vec::new();
        for (&scene, live) in &mut self.scenes {
            for item in live.groups.iter_mut().flat_map(|group| &mut group.items) {
                if !item.item.is_in_scene() {
                    // `adopt` finds out.
                    continue;
                }
                let visible = item.item.is_visible();
                if item.visible != visible {
                    item.visible = visible;
                    changes.push(OutsideChange::Visible(scene, item.id, visible));
                }
                let transform = item.item.transform();
                if item.transform != transform {
                    item.transform = transform;
                    if let Some(place) = place_of(&transform, item.item.source_size()) {
                        // Not placed again, because that would disturb a plugin
                        // that is still moving it.
                        item.placement = placement(&place);
                        changes.push(OutsideChange::Placed(scene, item.id, place));
                    }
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
            let offset = live.source.sync_offset();
            if live.model.sync_offset_ms != offset {
                live.model.sync_offset_ms = offset;
                changes.push(OutsideChange::Offset(id, offset));
            }
            for filter in &mut live.filters {
                let enabled = filter.source.is_enabled();
                if filter.model.enabled != enabled {
                    filter.model.enabled = enabled;
                    let filter = filter.model.id;
                    changes.push(OutsideChange::FilterEnabled(id, filter, enabled));
                }
            }
        }
        changes
    }

    /// Lets sources and filters complete their settings.
    pub(crate) fn complete_settings(&self) {
        for live in self.sources.values() {
            live.source.save();
            live.filters.iter().for_each(|filter| filter.source.save());
        }
    }

    /// Settings that plugins changed. Reading them all takes longer than
    /// [`Self::take_outside_changes`], so call this less often.
    pub(crate) fn take_outside_settings(&mut self) -> Vec<OutsideSettings> {
        let mut changes = Vec::new();
        for (&id, live) in &mut self.sources {
            let settings = settings(&live.source);
            if live.settings != settings {
                live.settings.clone_from(&settings);
                live.model.settings.clone_from(&settings);
                changes.push(OutsideSettings {
                    source: id,
                    filter: None,
                    settings,
                });
            }
            for filter in &mut live.filters {
                let settings = self::settings(&filter.source);
                if filter.settings != settings {
                    filter.settings.clone_from(&settings);
                    filter.model.settings.clone_from(&settings);
                    changes.push(OutsideSettings {
                        source: id,
                        filter: Some(filter.model.id),
                        settings,
                    });
                }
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

    /// Returns whether the canvases need another transition from now on.
    fn apply_transition(&mut self, core: &Obs, model: &Transition) -> bool {
        if let Some(live) = &mut self.transition
            && live.kind == model.kind
        {
            if live.settings != model.settings {
                for source in &live.sources {
                    source.reset(&data(&model.settings));
                }
                live.settings.clone_from(&model.settings);
            }
            return false;
        }
        let new = |name| {
            let is_cut = model.kind == Transition::CUT;
            (!is_cut)
                .then(|| obs::Source::new_private(core, &model.kind, name, &data(&model.settings)))
                .flatten()
        };
        let pair = new("Horizontal").zip(new("Vertical"));
        let new = pair.map(|(horizontal, vertical)| LiveTransition {
            kind: model.kind.clone(),
            settings: model.settings.clone(),
            sources: [horizontal, vertical],
        });
        let is_changed = self.transition.is_some() || new.is_some();
        if let Some(old) = std::mem::replace(&mut self.transition, new) {
            // The canvases show it until they get the new one.
            old.sources.into_iter().for_each(obs::Source::release);
        }
        is_changed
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
            name: source.name(),
            settings: settings(&source),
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
            self.name = self.source.name();
        }
        if self.model.settings != model.settings {
            self.source.reset(&data(&model.settings));
            self.settings = settings(&self.source);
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
                live.settings = settings(&live.source);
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
                settings: settings(&filter),
                source: filter,
            })
        })
        .collect()
}

impl LiveScene {
    fn new(canvases: &[Canvas; 2], model: &Scene) -> Option<Self> {
        let group = |layout: Layout| {
            let scene = canvases[layout as usize].new_scene(&model.name)?;
            Some(LiveGroup::new(scene))
        };
        Some(Self {
            name: model.name.clone(),
            groups: [group(Layout::Horizontal)?, group(Layout::Vertical)?],
        })
    }

    fn apply(&mut self, core: &Obs, model: &Scene, collection: &Collection, live: &Scenes) {
        for layout in Layout::ALL {
            let group = &mut self.groups[layout as usize];
            if self.name != model.name {
                group.scene.set_name(&model.name);
                group.name = group.scene.name();
            }
            group.apply(core, model.group(layout), |scene, item| {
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
    fn new(scene: obs::Scene) -> Self {
        Self {
            items: Vec::new(),
            name: scene.name(),
            scene,
        }
    }

    /// `add` puts the source of a new item into the scene.
    fn apply(
        &mut self,
        core: &Obs,
        model: &Group,
        add: impl Fn(&obs::Scene, &Item) -> Option<obs::Item>,
    ) {
        let mut before: Vec<_> = std::mem::take(&mut self.items);
        let old_order: Vec<_> = before.iter().map(|live| live.id).collect();
        for item in &model.items {
            let visible = model.is_shown(item);
            let known = before
                .iter()
                .position(|live| live.id == item.id && live.source == item.source);
            let live = match known {
                Some(index) => Some(before.swap_remove(index)),
                None => add(&self.scene, item).map(|live| LiveItem::new(live, item, visible)),
            };
            let live = live.map(|mut live| {
                live.apply(core, item, visible);
                live
            });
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
        let placement = placement(&model.place());
        item.place(&placement);
        item.set_visible(visible);
        Self {
            id: model.id,
            source: model.source,
            placement,
            transform: item.transform(),
            visible,
            transitions: [None, None],
            item,
        }
    }

    fn apply(&mut self, core: &Obs, model: &Item, visible: bool) {
        for (index, wanted) in [&model.appear, &model.vanish].into_iter().enumerate() {
            let live = &mut self.transitions[index];
            if live == wanted {
                continue;
            }
            let source = wanted.as_ref().and_then(|wanted| {
                let settings = data(&wanted.settings);
                let source = obs::Source::new_private(core, &wanted.kind, "Item", &settings)?;
                Some((source, wanted.duration_ms))
            });
            let transition = source
                .as_ref()
                .map(|(source, duration)| (source, *duration));
            self.item.set_transition(index == 0, transition);
            if let Some((source, _)) = source {
                source.release();
            }
            live.clone_from(wanted);
        }
        let placement = placement(&model.place());
        if self.placement != placement {
            self.item.place(&placement);
            self.placement = placement;
            self.transform = self.item.transform();
        }
        if self.visible != visible {
            self.item.set_visible(visible);
            self.visible = visible;
        }
    }
}

fn placement(item: &Place) -> Placement {
    let (rect, crop) = (item.rect, item.crop);
    Placement {
        rect: [rect.x, rect.y, rect.width, rect.height],
        rotation: item.rotation,
        crop: [crop.left, crop.top, crop.right, crop.bottom],
        flip: [item.flip.across, item.flip.down],
    }
}

/// How this app would place an item that a plugin moved. `None` while the
/// picture has no size.
fn place_of(transform: &Transform, (width, height): (u32, u32)) -> Option<Place> {
    let [left, top, right, bottom] = transform.crop;
    let (size, align) = match transform.bounds {
        Some(size) => (size, transform.align),
        None => {
            let width = width.checked_sub(left.checked_add(right)?)? as f32;
            let height = height.checked_sub(top.checked_add(bottom)?)? as f32;
            let scale = transform.scale;
            let size = (width * scale.0.abs(), height * scale.1.abs());
            (size, flipped_align(transform.align, scale))
        }
    };
    let rect = aligned(transform.position, size, align, transform.rotation);
    Some(Place {
        rect,
        crop: Crop {
            left,
            top,
            right,
            bottom,
        },
        rotation: transform.rotation,
        flip: Flip {
            across: transform.scale.0 < 0.0,
            down: transform.scale.1 < 0.0,
        },
    })
    .filter(Place::is_valid)
}

fn settings(source: &obs::Source) -> Map<String, Value> {
    serde_json::from_str(&source.settings().to_json()).unwrap_or_default()
}

fn data(settings: &Map<String, Value>) -> Data {
    serde_json::to_string(settings)
        .ok()
        .and_then(|json| Data::from_json(&json))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use twinframe_core::Rect;

    use super::*;

    const TRANSFORM: Transform = Transform {
        position: (10.0, 20.0),
        rotation: 0.0,
        scale: (-2.0, 1.0),
        align: 1 | 4, // Left and top.
        bounds: None,
        crop: [10, 0, 0, 0],
    };

    #[test]
    fn understands_a_scaled_and_flipped_item() {
        let place = place_of(&TRANSFORM, (110, 50)).unwrap();
        // 100 pixels are left, twice as wide, and mirrored to the left.
        let rect = Rect {
            x: -190.0,
            y: 20.0,
            width: 200.0,
            height: 50.0,
        };
        assert_eq!((place.rect, place.crop.left), (rect, 10));
        assert!(place.flip.across && !place.flip.down);
        assert_eq!(place_of(&TRANSFORM, (0, 0)), None);
    }

    #[test]
    fn a_box_needs_no_picture_size() {
        let transform = Transform {
            bounds: Some((300.0, 100.0)),
            ..TRANSFORM
        };
        let rect = place_of(&transform, (0, 0)).unwrap().rect;
        assert_eq!((rect.x, rect.y, rect.width), (10.0, 20.0, 300.0));
    }
}
