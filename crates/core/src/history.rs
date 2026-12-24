use crate::{Collection, Layout};

/// Undo and redo (SRC-07). Each layout has its own steps, so that undoing one
/// never changes the other (EDT-06). Steps about both, such as a new name, are
/// in both histories.
#[derive(Debug, Clone, Default)]
pub struct History {
    /// The newest is last.
    undo: Vec<Step>,
    redo: Vec<Step>,
}

#[derive(Debug, Clone)]
struct Step {
    /// `None` for both.
    layout: Option<Layout>,
    before: Collection,
    after: Collection,
}

impl Step {
    fn is_for(&self, layout: Layout) -> bool {
        self.layout.is_none_or(|own| own == layout)
    }
}

impl History {
    const LIMIT: usize = 100;

    /// Remembers a change.
    pub fn record(&mut self, before: Collection, after: &Collection) {
        if before == *after {
            return;
        }
        let layout = before.changed_layout(after);
        self.redo.retain(|step| match layout {
            Some(layout) => !step.is_for(layout),
            None => false,
        });
        if self.undo.len() == Self::LIMIT {
            self.undo.remove(0);
        }
        self.undo.push(Step {
            layout,
            before,
            after: after.clone(),
        });
    }

    /// Makes a change part of the last one.
    pub fn extend(&mut self, after: &Collection) {
        if let Some(step) = self.undo.pop() {
            self.record(step.before, after);
        }
    }

    /// Takes back the last change of a layout. Returns whether it did.
    pub fn undo(&mut self, layout: Layout, value: &mut Collection) -> bool {
        let Some((index, step)) = last(&self.undo, layout) else {
            return false;
        };
        let Some(changed) = value.with_change(&step.after, &step.before) else {
            return false;
        };
        *value = changed;
        self.redo.push(self.undo.remove(index));
        true
    }

    /// Repeats the last change of a layout that was undone. Returns whether it
    /// did.
    pub fn redo(&mut self, layout: Layout, value: &mut Collection) -> bool {
        let Some((index, step)) = last(&self.redo, layout) else {
            return false;
        };
        let Some(changed) = value.with_change(&step.before, &step.after) else {
            return false;
        };
        *value = changed;
        self.undo.push(self.redo.remove(index));
        true
    }

    pub fn can_undo(&self, layout: Layout) -> bool {
        last(&self.undo, layout).is_some()
    }

    pub fn can_redo(&self, layout: Layout) -> bool {
        last(&self.redo, layout).is_some()
    }
}

fn last(steps: &[Step], layout: Layout) -> Option<(usize, &Step)> {
    let mut steps = steps.iter().enumerate();
    steps.rfind(|(_, step)| step.is_for(layout))
}

#[cfg(test)]
mod tests {
    use serde_json::Map;

    use super::*;
    use crate::{
        Layout::{Horizontal, Vertical},
        ModelError, SceneId,
    };

    struct Editor {
        model: Collection,
        history: History,
    }

    impl Editor {
        fn new() -> Self {
            Self {
                model: Collection::default(),
                history: History::default(),
            }
        }

        fn edit<T>(&mut self, change: impl FnOnce(&mut Collection) -> Result<T, ModelError>) -> T {
            let before = self.model.clone();
            let result = change(&mut self.model).unwrap();
            self.history.record(before, &self.model);
            result
        }

        fn undo(&mut self, layout: Layout) -> bool {
            self.history.undo(layout, &mut self.model)
        }

        fn redo(&mut self, layout: Layout) -> bool {
            self.history.redo(layout, &mut self.model)
        }

        fn scene(&self) -> SceneId {
            self.model.current().id
        }

        fn count(&self, layout: Layout) -> usize {
            self.model.current().group(layout).items.len()
        }
    }

    fn add(editor: &mut Editor, layout: Layout) -> crate::ItemId {
        let scene = editor.scene();
        editor.edit(|model| model.add_source(scene, layout, "Colour", "colour", Map::new()))
    }

    #[test]
    fn undo_and_redo() {
        let mut editor = Editor::new();
        assert!(!editor.undo(Horizontal));
        add(&mut editor, Horizontal);
        add(&mut editor, Horizontal);
        let full = editor.model.clone();
        assert!(editor.undo(Horizontal) && editor.undo(Horizontal));
        assert_eq!(editor.count(Horizontal), 0);
        assert!(editor.model.sources().is_empty());
        assert!(!editor.undo(Horizontal));
        assert!(editor.redo(Horizontal) && editor.redo(Horizontal));
        assert_eq!(editor.model, full);

        assert!(editor.undo(Horizontal));
        add(&mut editor, Horizontal);
        assert!(
            !editor.history.can_redo(Horizontal),
            "a new change ends the redo list"
        );
    }

    #[test]
    fn each_layout_has_its_own_steps() {
        let mut editor = Editor::new();
        add(&mut editor, Horizontal);
        add(&mut editor, Vertical);
        assert!(editor.undo(Horizontal));
        assert_eq!((editor.count(Horizontal), editor.count(Vertical)), (0, 1));
        assert!(!editor.history.can_undo(Horizontal));
        // A change of one layout keeps the redo list of the other.
        add(&mut editor, Vertical);
        assert!(editor.redo(Horizontal));
        assert!(editor.undo(Vertical) && editor.undo(Vertical));
        assert_eq!((editor.count(Horizontal), editor.count(Vertical)), (1, 0));
    }

    #[test]
    fn a_linked_source_stays_while_one_layout_uses_it() {
        let mut editor = Editor::new();
        let scene = editor.scene();
        let item = add(&mut editor, Horizontal);
        let linked = editor.edit(|model| model.link(scene, item));
        assert!(editor.undo(Horizontal));
        assert_eq!((editor.count(Horizontal), editor.count(Vertical)), (0, 1));
        assert_eq!(editor.model.sources().len(), 1);
        // The last user goes, and then the first one comes back.
        editor.edit(|model| model.remove_item(scene, linked));
        assert!(editor.model.sources().is_empty());
        assert!(editor.redo(Horizontal));
        assert_eq!((editor.count(Horizontal), editor.count(Vertical)), (1, 0));
        assert_eq!(editor.model.sources().len(), 1);
    }

    #[test]
    fn changes_of_both_layouts_are_in_both_histories() {
        let mut editor = Editor::new();
        let first = editor.scene();
        let other = editor.edit(|model| model.add_scene("Other"));
        add(&mut editor, Vertical);
        // The new scene goes, and the later change of the vertical layout stays.
        assert!(editor.undo(Horizontal));
        assert!(editor.model.scene(other).is_err());
        assert_eq!(editor.count(Vertical), 1);
        assert!(editor.redo(Vertical));
        assert_eq!(editor.model.scenes()[1].id, other);

        editor.edit(|model| model.rename_scene(first, "Name"));
        assert!(editor.undo(Vertical));
        assert_eq!(editor.model.current().name, "Scene 1");
        assert!(!editor.history.redo.is_empty());
    }

    #[test]
    fn a_scene_never_shows_itself_after_an_undo() {
        let mut editor = Editor::new();
        let first = editor.scene();
        let other = editor.edit(|model| model.add_scene("Other"));
        editor.edit(|model| model.add_scene_item(first, Horizontal, other));
        assert!(editor.undo(Horizontal));
        editor.edit(|model| model.add_scene_item(other, Vertical, first));
        assert!(!editor.redo(Horizontal), "both would show each other");
        assert_eq!(editor.count(Horizontal), 0);
    }

    #[test]
    fn a_long_change_is_one_step() {
        let mut editor = Editor::new();
        let item = add(&mut editor, Horizontal);
        let source = editor.model.current().horizontal.items[0].source;
        editor.edit(|model| model.set_volume(source, 0.5));
        editor.model.set_volume(source, 0.4).unwrap();
        editor.history.extend(&editor.model);
        assert!(editor.undo(Vertical), "sound is shared");
        assert_eq!(editor.model.sources()[&source].volume, 1.0);
        assert!(editor.model.item(editor.scene(), item).is_ok());
        assert!(editor.redo(Vertical));
        assert_eq!(editor.model.sources()[&source].volume, 0.4);
    }

    #[test]
    fn keeps_a_limited_number_of_steps() {
        let mut editor = Editor::new();
        for _ in 0..150 {
            add(&mut editor, Horizontal);
        }
        assert_eq!(editor.history.undo.len(), History::LIMIT);
    }
}
