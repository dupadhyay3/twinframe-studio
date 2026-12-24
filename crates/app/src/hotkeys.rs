//! Shortcuts that also work while another app is in front (UX-02, AUD-08).

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::mpsc::{Receiver, Sender, channel},
};

use obs::{Hotkey, KeyCombination, Modifiers, Obs};
use serde::{Deserialize, Serialize};
use twinframe_core::{
    AppAction, Collection, Preferences, SceneId, Shortcut, SoundAction, SourceId,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Action {
    App(AppAction),
    Scene(SceneId),
    Sound(SourceId, SoundAction),
}

pub struct Hotkeys {
    live: BTreeMap<Action, (Shortcut, Option<Hotkey>)>,
    held: BTreeSet<Action>,
    sender: Sender<(Action, bool)>,
    events: Receiver<(Action, bool)>,
    /// On while the user chooses keys.
    pub paused: bool,
}

impl Hotkeys {
    pub fn new() -> Self {
        let (sender, events) = channel();
        Self {
            live: BTreeMap::new(),
            held: BTreeSet::new(),
            sender,
            events,
            paused: false,
        }
    }

    /// Registers what the user has chosen, and nothing else.
    pub fn apply(&mut self, core: &Obs, preferences: &Preferences, model: &Collection) {
        let mut wanted = BTreeMap::new();
        if !self.paused {
            let app = preferences.hotkeys.iter();
            wanted.extend(app.map(|(&action, keys)| (Action::App(action), keys)));
            for scene in model.scenes() {
                wanted.extend(
                    scene
                        .hotkey
                        .iter()
                        .map(|keys| (Action::Scene(scene.id), keys)),
                );
            }
            for (&id, source) in model.sources() {
                let sound = source.hotkeys.iter();
                wanted.extend(sound.map(|(&action, keys)| (Action::Sound(id, action), keys)));
            }
        }
        self.live
            .retain(|action, (keys, _)| wanted.get(action) == Some(&&*keys));
        for (action, keys) in wanted {
            self.live.entry(action).or_insert_with(|| {
                let sender = self.sender.clone();
                let hotkey = combination(keys).and_then(|combination| {
                    Hotkey::new(core, &format!("{action:?}"), combination, move |pressed| {
                        // Fails only while the app closes.
                        let _ = sender.send((action, pressed));
                    })
                });
                (keys.clone(), hotkey)
            });
        }
        // Also when the key was released after its shortcut was removed.
        self.held.retain(|action| self.live.contains_key(action));
    }

    /// The shortcuts that were pressed since the last call, in order.
    pub fn poll(&mut self) -> Vec<Action> {
        let mut pressed = Vec::new();
        for (action, is_press) in self.events.try_iter() {
            if !self.live.contains_key(&action) {
                continue;
            }
            if is_press {
                self.held.insert(action);
                pressed.push(action);
            } else {
                self.held.remove(&action);
            }
        }
        pressed
    }

    /// The sources that a push-to-talk or push-to-mute key silences now.
    pub fn silent(&self, model: &Collection) -> BTreeSet<SourceId> {
        let holds = |id, action| self.held.contains(&Action::Sound(id, action));
        let is_silent = |id, hotkeys: &BTreeMap<SoundAction, Shortcut>| {
            let waits = hotkeys.contains_key(&SoundAction::PushToTalk)
                && !holds(id, SoundAction::PushToTalk);
            waits || holds(id, SoundAction::PushToMute)
        };
        let sources = model.sources().iter();
        sources
            .filter(|(id, source)| is_silent(**id, &source.hotkeys))
            .map(|(&id, _)| id)
            .collect()
    }
}

fn combination(keys: &Shortcut) -> Option<KeyCombination> {
    let modifiers = Modifiers {
        shift: keys.shift,
        control: keys.control,
        alt: keys.alt,
        command: keys.command,
    };
    KeyCombination::new(&keys.key, modifiers)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_held_key_decides_who_is_heard() {
        let mut model = Collection::default();
        let source = model.add_global_audio("Mic", "microphone").unwrap();
        let mut hotkeys = Hotkeys::new();
        let press = |hotkeys: &mut Hotkeys, model: &Collection, action, is_press| {
            let action = Action::Sound(source, action);
            let keys = Shortcut::from_qt(0x41, 0, false).unwrap();
            hotkeys.live.entry(action).or_insert((keys, None));
            hotkeys.sender.send((action, is_press)).unwrap();
            hotkeys.poll();
            hotkeys.silent(model).contains(&source)
        };
        assert!(press(&mut hotkeys, &model, SoundAction::PushToMute, true));
        assert!(!press(&mut hotkeys, &model, SoundAction::PushToMute, false));

        let keys = Shortcut::from_qt(0x41, 0, false);
        model
            .set_sound_hotkey(source, SoundAction::PushToTalk, keys)
            .unwrap();
        assert!(hotkeys.silent(&model).contains(&source), "not held yet");
        assert!(!press(&mut hotkeys, &model, SoundAction::PushToTalk, true));
        assert!(press(&mut hotkeys, &model, SoundAction::PushToTalk, false));
    }
}
