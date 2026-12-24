use std::collections::BTreeSet;

use obs::Obs;

/// How a source is listed in the Add source menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Category {
    Capture,
    Media,
    Audio,
    /// Pictures from plugins, and less common ones.
    Other,
}

/// One entry of the Add source menu (SRC-02 to SRC-05, SRC-09, AUD-02).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceChoice {
    pub label: String,
    pub category: Category,
    /// The `libobs` source type.
    pub kind: String,
}

use Category::{Audio, Capture, Media, Other};

/// The usual sources, with plain names. Every platform is listed; only types from
/// loaded modules are offered.
const CHOICES: &[(&str, Category, &str)] = &[
    // Windows
    ("Display", Capture, "monitor_capture"),
    ("Window", Capture, "window_capture"),
    ("Game", Capture, "game_capture"),
    ("Camera", Capture, "dshow_input"),
    ("Microphone", Audio, "wasapi_input_capture"),
    ("Desktop audio", Audio, "wasapi_output_capture"),
    ("App audio", Audio, "wasapi_process_output_capture"),
    // macOS
    ("Screen, window or app", Capture, "screen_capture"),
    ("Camera", Capture, "macos-avcapture"),
    ("Capture card", Capture, "macos-avcapture-fast"),
    ("Microphone", Audio, "coreaudio_input_capture"),
    ("Desktop audio", Audio, "sck_audio_capture"),
    // Linux: the desktop asks what to show. The others only work with X11, so
    // they miss the windows of a Wayland desktop.
    (
        "Screen or window",
        Capture,
        "pipewire-screen-capture-source",
    ),
    ("Display", Capture, "xshm_input_v2"),
    ("Window", Capture, "xcomposite_input"),
    ("Camera", Capture, "v4l2_input"),
    ("Microphone", Audio, "pulse_input_capture"),
    ("Desktop audio", Audio, "pulse_output_capture"),
    // All
    ("Browser", Media, "browser_source"),
    ("Image", Media, "image_source"),
    ("Image slideshow", Media, "slideshow"),
    ("Video or sound file", Media, "ffmpeg_source"),
    ("Text", Media, "text_gdiplus"),
    ("Text", Media, "text_ft2_source"),
    ("Colour", Media, "color_source"),
];

/// The sources that this computer can add: the usual ones, then the others and
/// those of plugins with their own names (PLG-01). Load the modules first.
pub fn source_choices(core: &Obs) -> Vec<SourceChoice> {
    let mut choices: Vec<SourceChoice> = Vec::new();
    // Without those that a newer one replaces, such as the old window capture of
    // macOS.
    let offered = core.input_kinds();
    let mut usual = BTreeSet::new();
    for &(label, category, kind) in CHOICES {
        let latest = core.latest_source_kind(kind);
        let Some(kind) = latest.filter(|kind| offered.iter().any(|other| other.id == *kind)) else {
            continue;
        };
        usual.insert(kind.clone());
        // Windows has two text sources; the first one listed is better there.
        if choices.iter().all(|choice| choice.label != label) {
            choices.push(SourceChoice {
                label: label.into(),
                category,
                kind,
            });
        }
    }
    let others = offered.into_iter();
    let others = others.filter(|kind| !usual.contains(&kind.id));
    choices.extend(others.map(|kind| SourceChoice {
        category: if kind.is_sound() { Audio } else { Other },
        label: kind.name,
        kind: kind.id,
    }));
    choices
}
