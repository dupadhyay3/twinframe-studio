use std::collections::BTreeSet;

use super::{Collection, Layout, free_name};

impl Collection {
    /// The layout that differs between two versions, or `None` if the change is
    /// about both layouts or neither.
    pub(crate) fn changed_layout(&self, other: &Self) -> Option<Layout> {
        // Adding or removing a source belongs to the layout that shows it.
        let mut sources = self.sources.iter();
        let is_shared = self.scenes.len() != other.scenes.len()
            || self.global_audio != other.global_audio
            || self.transition != other.transition
            || sources.any(|(id, source)| other.sources.get(id).is_some_and(|o| o != source));
        let scenes = || self.scenes.iter().zip(&other.scenes);
        let is_shared = is_shared
            || scenes().any(|(a, b)| {
                (a.id, &a.name, &a.hotkey, &a.transition)
                    != (b.id, &b.name, &b.hotkey, &b.transition)
            });
        if is_shared {
            return None;
        }
        let [horizontal, vertical] =
            Layout::ALL.map(|layout| scenes().any(|(a, b)| a.group(layout) != b.group(layout)));
        match (horizontal, vertical) {
            (true, false) => Some(Layout::Horizontal),
            (false, true) => Some(Layout::Vertical),
            _ => None,
        }
    }

    /// Makes the change that leads from one version to another in this one, and
    /// keeps everything else. `None` if that is not possible.
    pub(crate) fn with_change(&self, from: &Self, to: &Self) -> Option<Self> {
        let mut next = self.clone();
        next.scenes
            .retain(|scene| from.scene(scene.id).is_err() || to.scene(scene.id).is_ok());
        for (index, scene) in to.scenes.iter().enumerate() {
            let (Ok(old), Ok(new)) = (from.scene(scene.id), next.scene_mut(scene.id)) else {
                if from.scene(scene.id).is_err() && next.scene(scene.id).is_err() {
                    let index = index.min(next.scenes.len());
                    next.scenes.insert(index, scene.clone());
                }
                continue;
            };
            take(&mut new.name, &old.name, &scene.name);
            take(&mut new.hotkey, &old.hotkey, &scene.hotkey);
            take(&mut new.transition, &old.transition, &scene.transition);
            for layout in Layout::ALL {
                take(
                    new.group_mut(layout),
                    old.group(layout),
                    scene.group(layout),
                );
            }
        }
        take(&mut next.global_audio, &from.global_audio, &to.global_audio);
        take(&mut next.transition, &from.transition, &to.transition);

        for (&id, source) in &to.sources {
            let is_changed = from.sources.get(&id).is_some_and(|old| old != source);
            let source = next.sources.entry(id).or_insert_with(|| source.clone());
            if is_changed {
                source.clone_from(&to.sources[&id]);
            }
        }
        next.next_id = next.next_id.max(to.next_id);
        next.settle().then_some(next)
    }

    /// Puts things in order after a change that was made for another version.
    fn settle(&mut self) -> bool {
        // A scene can be gone that others show.
        let scenes: BTreeSet<_> = self.scenes.iter().map(|scene| scene.id).collect();
        self.sources
            .retain(|_, source| source.scene.is_none_or(|scene| scenes.contains(&scene)));
        if !self.repair() {
            return false;
        }
        let shows_itself = self.scenes.iter().any(|scene| {
            let items = Layout::ALL.map(|layout| &scene.group(layout).items);
            let mut inner = items.into_iter().flatten();
            inner.any(|item| {
                let shown = self.sources[&item.source].scene;
                shown.is_some_and(|shown| !self.can_show(scene.id, shown))
            })
        });
        if shows_itself {
            return false;
        }

        let mut names = BTreeSet::new();
        for scene in &mut self.scenes {
            scene.name = free_name(scene.name.clone(), |name| names.contains(name));
            names.insert(scene.name.clone());
        }
        let mut names = BTreeSet::new();
        for source in self.sources.values_mut() {
            source.name = free_name(source.name.clone(), |name| names.contains(name));
            names.insert(source.name.clone());
        }
        true
    }
}

fn take<T: Clone + PartialEq>(value: &mut T, from: &T, to: &T) {
    if from != to {
        value.clone_from(to);
    }
}
