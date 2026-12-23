//! Takes over what plugins add, remove, rename and sort in `libobs` (UX-08).

use std::{collections::BTreeMap, mem};

use obs::{Canvas, FoundItem, Meter, Obs};
use obs_sys::obs_source_t;
use twinframe_core::{
    Collection, Filter, Item, ItemId, Layout, ModelError, SceneId, Source, SourceId,
};

use super::{
    LiveFilter, LiveGroup, LiveItem, LiveScene, LiveSource, Scenes, place_of, placement, settings,
};

impl Scenes {
    /// Changes the model to what `libobs` has now. The model must be the one of
    /// the last [`Self::apply`]. Returns whether it has to be applied again.
    pub(crate) fn adopt(
        &mut self,
        core: &Obs,
        canvases: &[Canvas; 2],
        model: &mut Collection,
    ) -> bool {
        let before = model.clone();
        let mut is_changed = self.drop_removed_scenes(model);
        self.adopt_scenes(canvases, model);
        for (&id, live) in &mut self.sources {
            if live.source.is_removed() {
                model.remove_source(id);
                continue;
            }
            let name = live.source.name();
            if live.name != name {
                is_changed |= model.rename_source(id, &name).is_err();
                live.model.name.clone_from(&name);
                live.name = name;
            }
            live.adopt_filters(id, model);
        }
        let mut scenes = mem::take(&mut self.scenes);
        let shown: Vec<_> = scenes
            .iter()
            .map(|(&id, live)| (id, live.groups.each_ref().map(|group| group.scene.source())))
            .collect();
        for (&id, live) in &mut scenes {
            for layout in Layout::ALL {
                let group = &mut live.groups[layout as usize];
                self.adopt_items(core, model, (id, layout), group, &shown);
            }
        }
        self.scenes = scenes;
        is_changed || *model != before
    }

    /// Returns whether one of them has to come back.
    fn drop_removed_scenes(&mut self, model: &mut Collection) -> bool {
        let is_removed =
            |live: &LiveScene| live.groups.iter().any(|group| group.scene.is_removed());
        let scenes = self.scenes.iter();
        let removed: Vec<_> = scenes
            .filter(|(_, live)| is_removed(live))
            .map(|(&id, _)| id)
            .collect();
        let mut comes_back = false;
        for id in removed {
            // The last one must stay.
            if model.remove_scene(id).is_err() {
                self.scenes.remove(&id);
                self.shown = None;
                comes_back = true;
            }
        }
        comes_back
    }

    fn adopt_scenes(&mut self, canvases: &[Canvas; 2], model: &mut Collection) {
        for (&id, live) in &mut self.scenes {
            for group in &mut live.groups {
                let name = group.scene.name();
                if group.name != name && model.rename_scene(id, &name).is_ok() {
                    // The other layout follows.
                    group.name.clone_from(&name);
                    live.name = String::new();
                }
            }
        }

        let held = self.held.iter().filter_map(|held| held.live.as_ref());
        let before = self.before.iter().map(|(live, _)| live);
        let known: Vec<_> = self
            .scenes
            .values()
            .chain(held)
            .chain(before)
            .flat_map(|live| live.groups.iter().map(|group| group.scene.source()))
            .collect();
        let [horizontal, vertical] = canvases
            .each_ref()
            .map(|canvas| canvas.other_scenes(&known));
        // One with the same name on the other canvas is the same scene.
        let mut pairs: BTreeMap<String, [Option<obs::Scene>; 2]> = BTreeMap::new();
        for (index, scenes) in [horizontal, vertical].into_iter().enumerate() {
            for scene in scenes {
                let pair = pairs.entry(scene.name()).or_default();
                pair[index] = Some(scene);
            }
        }
        for (name, pair) in pairs {
            let mut canvases = canvases.iter();
            let groups = pair.map(|scene| {
                let canvas = canvases.next()?;
                scene
                    .or_else(|| canvas.new_scene(&name))
                    .map(LiveGroup::new)
            });
            if let [Some(horizontal), Some(vertical)] = groups
                && let Ok(id) = model.add_scene(&name)
            {
                let groups = [horizontal, vertical];
                self.scenes.insert(id, LiveScene { name, groups });
            }
        }
    }

    fn adopt_items(
        &mut self,
        core: &Obs,
        model: &mut Collection,
        (scene, layout): (SceneId, Layout),
        group: &mut LiveGroup,
        shown: &[(SceneId, [*mut obs_source_t; 2])],
    ) {
        if model.scene(scene).is_err() {
            return;
        }
        let mut live = mem::take(&mut group.items);
        let old_order: Vec<_> = live.iter().map(|live| live.id).collect();
        for found in group.scene.items() {
            if let Some(index) = live.iter().position(|live| found.is(&live.item)) {
                group.items.push(live.remove(index));
                continue;
            }
            let scene_of = |source| {
                let mut shown = shown.iter();
                shown.find(|(_, sources)| sources.contains(&source))
            };
            let added = if let Some(&(shown, _)) = scene_of(found.source()) {
                model.add_scene_item(scene, layout, shown)
            } else {
                self.adopt_source(core, model, &found)
                    .and_then(|source| model.add_item(scene, layout, source))
            };
            // A group or a source of an unknown type stays with its plugin.
            if let Ok(id) = added
                && let Some(item) = adopt_item(model, scene, id, found)
            {
                group.items.push(item);
            }
        }
        for gone in live {
            // Its source can be gone already, and the item with it.
            let _ = model.remove_item(scene, gone.id);
        }
        let order: Vec<_> = group.items.iter().map(|live| live.id).collect();
        if order != old_order {
            let _ = model.set_order(scene, layout, &order);
        }
    }

    fn adopt_source(
        &mut self,
        core: &Obs,
        model: &mut Collection,
        found: &FoundItem,
    ) -> Result<SourceId, ModelError> {
        let known = |live: &LiveSource| live.source.as_ptr() == found.source();
        if let Some((&id, _)) = self.sources.iter().find(|(_, live)| known(live)) {
            return Ok(id);
        }
        let source = found.input(core).ok_or(ModelError::NoSource)?;
        let filters = LiveFilter::all_of(&source, &[], model);
        let new = Source {
            name: source.name(),
            kind: source.kind(),
            scene: None,
            settings: settings(&source),
            volume: source.volume().clamp(0.0, 1.0),
            muted: source.is_muted(),
            filters: filters.iter().map(|live| live.model.clone()).collect(),
            sync_offset_ms: source.sync_offset(),
            monitored: source.is_monitored(),
            tracks: source.tracks(),
            hotkeys: BTreeMap::new(),
        };
        let id = model.push_source(new.clone());
        let live = LiveSource {
            name: new.name.clone(),
            settings: new.settings.clone(),
            model: new,
            meter: source
                .has_audio()
                .then(|| Meter::new(core, &source))
                .flatten(),
            silent: false,
            filters,
            source,
        };
        self.sources.insert(id, live);
        Ok(id)
    }
}

fn adopt_item(
    model: &mut Collection,
    scene: SceneId,
    id: ItemId,
    found: FoundItem,
) -> Option<LiveItem> {
    let item = found.take();
    let visible = item.is_visible();
    // Without a picture there is no size yet, and it fills the layout like a
    // source that was added here.
    let place = place_of(&item.transform(), item.source_size());
    if let Some(place) = &place {
        model.set_place_locked(scene, id, place).ok()?;
    }
    model.set_visible(scene, id, visible).ok()?;
    let added: &Item = model.item(scene, id).ok()?.1;
    if place.is_none() {
        item.place(&placement(&added.place()));
    }
    Some(LiveItem {
        id,
        source: added.source,
        placement: placement(&added.place()),
        transform: item.transform(),
        visible,
        transitions: [None, None],
        item,
    })
}

impl LiveSource {
    fn adopt_filters(&mut self, id: SourceId, model: &mut Collection) {
        let found = self.source.filters();
        let is_same = found.len() == self.filters.len()
            && found.iter().zip(&self.filters).all(|(found, live)| {
                found.as_ptr() == live.source.as_ptr() && found.name() == live.model.name
            });
        found.into_iter().for_each(obs::Source::release);
        if is_same {
            return;
        }
        let known: Vec<_> = self
            .filters
            .iter()
            .map(|live| (live.source.as_ptr(), live.model.clone()))
            .collect();
        let new = LiveFilter::all_of(&self.source, &known, model);
        // Those that stay are in the new list too.
        for old in mem::replace(&mut self.filters, new) {
            old.source.release();
        }
        let filters: Vec<_> = self.filters.iter().map(|live| live.model.clone()).collect();
        self.model.filters.clone_from(&filters);
        // The source is in the model, because `libobs` got it from there.
        let _ = model.set_filters(id, filters);
    }
}

impl LiveFilter {
    /// The filters that a source has now. Known ones keep their number.
    fn all_of(
        source: &obs::Source,
        known: &[(*mut obs_source_t, Filter)],
        model: &mut Collection,
    ) -> Vec<Self> {
        let filters = source.filters().into_iter();
        filters
            .map(|source| {
                let known = known.iter().find(|(raw, _)| *raw == source.as_ptr());
                let settings = settings(&source);
                let model = Filter {
                    id: known.map_or_else(|| model.new_filter_id(), |(_, filter)| filter.id),
                    name: source.name(),
                    kind: source.kind(),
                    settings: settings.clone(),
                    enabled: source.is_enabled(),
                };
                Self {
                    model,
                    settings,
                    source,
                }
            })
            .collect()
    }
}
