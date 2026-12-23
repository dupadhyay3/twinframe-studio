/// Undo and redo, by keeping earlier copies of a value (SRC-07).
#[derive(Debug, Clone)]
pub struct History<T> {
    undo: Vec<T>,
    redo: Vec<T>,
}

impl<T> Default for History<T> {
    fn default() -> Self {
        Self {
            undo: Vec::new(),
            redo: Vec::new(),
        }
    }
}

impl<T: Clone + PartialEq> History<T> {
    const LIMIT: usize = 100;

    /// Remembers the value from before a change.
    pub fn record(&mut self, before: T) {
        if self.undo.last() == Some(&before) {
            return;
        }
        if self.undo.len() == Self::LIMIT {
            self.undo.remove(0);
        }
        self.undo.push(before);
        self.redo.clear();
    }

    /// Restores the value from before the last change. Returns whether it did.
    pub fn undo(&mut self, value: &mut T) -> bool {
        Self::step(&mut self.undo, &mut self.redo, value)
    }

    /// Repeats the last change that was undone. Returns whether it did.
    pub fn redo(&mut self, value: &mut T) -> bool {
        Self::step(&mut self.redo, &mut self.undo, value)
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    fn step(from: &mut Vec<T>, to: &mut Vec<T>, value: &mut T) -> bool {
        let Some(next) = from.pop() else {
            return false;
        };
        to.push(std::mem::replace(value, next));
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn undo_and_redo() {
        let mut history = History::default();
        let mut value = 1;
        assert!(!history.undo(&mut value));

        history.record(value);
        value = 2;
        history.record(value);
        value = 3;
        assert!(history.undo(&mut value));
        assert_eq!(value, 2);
        assert!(history.redo(&mut value));
        assert_eq!(value, 3);

        assert!(history.undo(&mut value));
        history.record(value);
        value = 9;
        assert!(!history.can_redo(), "a new change ends the redo list");
        assert!(history.undo(&mut value) && history.undo(&mut value));
        assert_eq!(value, 1);
        assert!(!history.can_undo());
    }

    #[test]
    fn keeps_a_limited_number_of_steps() {
        let mut history = History::default();
        for value in 0..500 {
            history.record(value);
        }
        assert_eq!(history.undo.len(), History::<i32>::LIMIT);
    }
}
