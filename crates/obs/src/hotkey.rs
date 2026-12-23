use std::ffi::c_void;

use crate::{Obs, c_text, flag_bits};

/// A key with the modifier keys that must be held.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyCombination {
    key: obs_sys::obs_key_t,
    modifiers: u32,
}

/// The modifier keys of a [`KeyCombination`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Modifiers {
    pub shift: bool,
    pub control: bool,
    pub alt: bool,
    /// The Command key on macOS and the Windows key on Windows.
    pub command: bool,
}

impl KeyCombination {
    /// `key` is a name such as `OBS_KEY_F9`. `None` if `libobs` does not know it.
    pub fn new(key: &str, modifiers: Modifiers) -> Option<Self> {
        use obs_sys::obs_interaction_flags as flags;

        let name = c_text(key);
        // SAFETY: the name is valid and only read.
        let key = unsafe { obs_sys::obs_key_from_name(name.as_ptr()) };
        let modifiers = [
            (modifiers.shift, flags::INTERACT_SHIFT_KEY),
            (modifiers.control, flags::INTERACT_CONTROL_KEY),
            (modifiers.alt, flags::INTERACT_ALT_KEY),
            (modifiers.command, flags::INTERACT_COMMAND_KEY),
        ]
        .into_iter()
        .filter(|(held, _)| *held)
        .fold(0, |all, (_, flag)| all | flag_bits(flag));
        (key != obs_sys::obs_key::OBS_KEY_NONE).then_some(Self { key, modifiers })
    }
}

type Pressed = Box<dyn Fn(bool) + Send + Sync>;

/// A key combination that works in every app, until it is dropped (UX-02).
pub struct Hotkey {
    id: obs_sys::obs_hotkey_id,
    /// `libobs` holds a pointer to the inner box.
    pressed: *mut Pressed,
    _core: Obs,
}

impl Hotkey {
    /// `pressed` runs on another thread, with `true` for a press and `false`
    /// for a release. It must not wait for anything.
    pub fn new(
        core: &Obs,
        name: &str,
        keys: KeyCombination,
        pressed: impl Fn(bool) + Send + Sync + 'static,
    ) -> Option<Self> {
        let name = c_text(name);
        let pressed: *mut Pressed = Box::into_raw(Box::new(Box::new(pressed)));
        // SAFETY: the core is running and copies the texts. `pressed` lives
        // until `drop` has unregistered the hotkey.
        let id = unsafe {
            obs_sys::obs_hotkey_register_frontend(
                name.as_ptr(),
                name.as_ptr(),
                Some(call),
                pressed.cast(),
            )
        };
        let hotkey = Self {
            id,
            pressed,
            _core: core.clone(),
        };
        // `OBS_INVALID_HOTKEY_ID`, which `bindgen` cannot read.
        if id == obs_sys::obs_hotkey_id::MAX {
            return None;
        }
        let mut raw = obs_sys::obs_key_combination_t {
            modifiers: keys.modifiers,
            key: keys.key,
        };
        // SAFETY: the hotkey exists and the call copies the combination.
        unsafe { obs_sys::obs_hotkey_load_bindings(id, &mut raw, 1) }
        Some(hotkey)
    }
}

impl Drop for Hotkey {
    fn drop(&mut self) {
        // SAFETY: `libobs` calls hotkeys while it holds the lock that
        // `unregister` takes, so nothing uses the box afterwards. An invalid ID
        // is ignored.
        unsafe {
            obs_sys::obs_hotkey_unregister(self.id);
            drop(Box::from_raw(self.pressed));
        }
    }
}

extern "C" fn call(
    pressed: *mut c_void,
    _: obs_sys::obs_hotkey_id,
    _: *mut obs_sys::obs_hotkey_t,
    is_press: bool,
) {
    // SAFETY: `Hotkey` keeps the box alive while the hotkey is registered.
    let pressed = unsafe { &*pressed.cast::<Pressed>() };
    pressed(is_press);
}
