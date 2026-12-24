//! Keys that work in every app (UX-02).

use std::fmt;

use serde::{Deserialize, Serialize};

/// A key with the modifier keys that must be held.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shortcut {
    /// The `libobs` name, such as `OBS_KEY_F9`.
    pub key: String,
    #[serde(default)]
    pub control: bool,
    #[serde(default)]
    pub alt: bool,
    #[serde(default)]
    pub shift: bool,
    /// The Command key on macOS and the Windows key on Windows.
    #[serde(default)]
    pub command: bool,
}

/// What a shortcut can do in every collection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AppAction {
    GoLive,
    EndLive,
    /// Starts or stops recording.
    Record,
    /// Pauses or resumes the recording.
    PauseRecording,
    /// Continues the recording in a new file.
    SplitRecording,
    AddChapter,
    SaveReplay,
    Screenshot,
    /// Starts or stops the virtual camera.
    Camera,
    /// Starts or ends Studio Mode.
    Studio,
    /// Shows viewers the edited scene.
    PutOnAir,
}

impl AppAction {
    pub const ALL: [Self; 11] = [
        Self::GoLive,
        Self::EndLive,
        Self::Record,
        Self::PauseRecording,
        Self::SplitRecording,
        Self::AddChapter,
        Self::SaveReplay,
        Self::Screenshot,
        Self::Camera,
        Self::Studio,
        Self::PutOnAir,
    ];
}

/// What a shortcut can do with one sound (AUD-08).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SoundAction {
    /// Mutes or unmutes.
    Mute,
    /// Heard only while the key is held.
    PushToTalk,
    /// Silent while the key is held.
    PushToMute,
}

impl SoundAction {
    pub const ALL: [Self; 3] = [Self::Mute, Self::PushToTalk, Self::PushToMute];
}

impl Shortcut {
    /// Reads a key press of Qt: a `Qt::Key` and `Qt::KeyboardModifiers`. `None`
    /// for a key that `libobs` does not know, or for a modifier key alone.
    pub fn from_qt(key: u32, modifiers: u32, is_mac: bool) -> Option<Self> {
        const SHIFT: u32 = 0x0200_0000;
        const CONTROL: u32 = 0x0400_0000;
        const ALT: u32 = 0x0800_0000;
        const META: u32 = 0x1000_0000;
        const KEYPAD: u32 = 0x2000_0000;

        let held = |flag| modifiers & flag != 0;
        // Qt gives the character, so Shift and 1 arrive as "!".
        const ABOVE_DIGITS: &str = ")!@#$%^&*(";
        let character = char::from_u32(key).filter(char::is_ascii);
        let digit = character
            .filter(|_| held(SHIFT))
            .and_then(|character| ABOVE_DIGITS.find(character));
        let name = match (character, digit) {
            (_, Some(digit)) => digit.to_string(),
            (Some(digit @ '0'..='9'), _) if held(KEYPAD) => format!("NUM{digit}"),
            (Some(letter @ ('0'..='9' | 'A'..='Z')), _) => letter.into(),
            (Some(sign), _) => sign_name(sign, held(KEYPAD))?.into(),
            _ => match key {
                0x0100_0030..=0x0100_0047 => format!("F{}", key - 0x0100_0030 + 1),
                _ => special_name(key)?.into(),
            },
        };
        // Qt swaps these on macOS.
        let (control, command) = if is_mac {
            (held(META), held(CONTROL))
        } else {
            (held(CONTROL), held(META))
        };
        Some(Self {
            key: format!("OBS_KEY_{name}"),
            control,
            alt: held(ALT),
            shift: held(SHIFT),
            command,
        })
    }
}

fn sign_name(sign: char, keypad: bool) -> Option<&'static str> {
    Some(match (sign, keypad) {
        ('*', true) => "NUMASTERISK",
        ('+', true) => "NUMPLUS",
        ('-', true) => "NUMMINUS",
        ('.', true) => "NUMPERIOD",
        ('/', true) => "NUMSLASH",
        (' ', _) => "SPACE",
        ('\'', _) => "APOSTROPHE",
        ('+', _) => "PLUS",
        (',', _) => "COMMA",
        ('-', _) => "MINUS",
        ('.', _) => "PERIOD",
        ('/', _) => "SLASH",
        (';', _) => "SEMICOLON",
        ('=', _) => "EQUAL",
        ('[', _) => "BRACKETLEFT",
        ('\\', _) => "BACKSLASH",
        (']', _) => "BRACKETRIGHT",
        ('`', _) => "QUOTELEFT",
        _ => return None,
    })
}

fn special_name(key: u32) -> Option<&'static str> {
    Some(match key {
        0x0100_0001 => "TAB",
        0x0100_0003 => "BACKSPACE",
        0x0100_0004 => "RETURN",
        0x0100_0005 => "ENTER",
        0x0100_0006 => "INSERT",
        0x0100_0007 => "DELETE",
        0x0100_0008 => "PAUSE",
        0x0100_0009 => "PRINT",
        0x0100_0010 => "HOME",
        0x0100_0011 => "END",
        0x0100_0012 => "LEFT",
        0x0100_0013 => "UP",
        0x0100_0014 => "RIGHT",
        0x0100_0015 => "DOWN",
        0x0100_0016 => "PAGEUP",
        0x0100_0017 => "PAGEDOWN",
        0x0100_0070 => "VOLUMEDOWN",
        0x0100_0071 => "VOLUMEMUTE",
        0x0100_0072 => "VOLUMEUP",
        0x0100_0080 => "MEDIAPLAY",
        0x0100_0081 => "MEDIASTOP",
        0x0100_0082 => "MEDIAPREVIOUS",
        0x0100_0083 => "MEDIANEXT",
        _ => return None,
    })
}

impl fmt::Display for Shortcut {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let command = if cfg!(target_os = "macos") {
            "Cmd"
        } else {
            "Win"
        };
        for (held, name) in [
            (self.control, "Ctrl"),
            (self.alt, "Alt"),
            (self.shift, "Shift"),
            (self.command, command),
        ] {
            if held {
                write!(f, "{name} + ")?;
            }
        }
        let key = self.key.trim_start_matches("OBS_KEY_");
        let (place, key) = match key.strip_prefix("NUM") {
            Some(rest) => ("Keypad ", rest),
            None => ("", key),
        };
        let (first, rest) = key.split_at(key.len().min(1));
        write!(f, "{place}{first}{}", rest.to_lowercase())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_keys_of_qt() {
        let read = |key, modifiers| {
            let shortcut = Shortcut::from_qt(key, modifiers, false);
            shortcut.map(|shortcut| (shortcut.key.clone(), shortcut.to_string()))
        };
        let both = |key: &str, text: &str| Some((key.to_string(), text.to_string()));
        assert_eq!(read(0x0100_0038, 0), both("OBS_KEY_F9", "F9"));
        assert_eq!(
            read(0x41, 0x0600_0000),
            both("OBS_KEY_A", "Ctrl + Shift + A")
        );
        assert_eq!(read(0x21, 0x0200_0000), both("OBS_KEY_1", "Shift + 1"));
        assert_eq!(read(0x35, 0x2000_0000), both("OBS_KEY_NUM5", "Keypad 5"));
        assert_eq!(read(0x0100_0016, 0), both("OBS_KEY_PAGEUP", "Pageup"));
        assert_eq!(read(0x0100_0020, 0x0200_0000), None, "Shift alone");
    }

    #[test]
    fn macos_swaps_control_and_command() {
        let shortcut = Shortcut::from_qt(0x41, 0x0400_0000, true).unwrap();
        assert!(shortcut.command && !shortcut.control);
    }
}
