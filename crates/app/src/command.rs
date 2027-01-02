use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use twinframe_core::{
    Crop, FilterId, Flip, ItemId, Layout, Look, Move, Panels, Platform, Rect, SceneId, Settings,
    SourceId, StreamDetails,
};

use crate::hotkeys::Action;

/// What the previews show in Studio Mode (VID-04).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum StudioView {
    /// One layout of the edited scene, and beside it the same one on air.
    Beside,
    /// Both layouts of the edited scene.
    Edited,
    /// Both layouts as viewers see them.
    OnAir,
}

/// What the interface can ask for. `ui/Backend.qml` sends these as JSON.
#[derive(Debug, Deserialize)]
#[serde(
    tag = "do",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum Command {
    SelectScene {
        scene: SceneId,
    },
    /// Puts the scene at a position in the list on air, for plugins and tests.
    SelectSceneAt {
        index: usize,
    },
    /// Edits the scene at a position in the list, in Studio Mode.
    SelectPreviewAt {
        index: usize,
    },
    /// Keeps the scene on air as it is while others are edited (VID-04).
    SetStudio {
        on: bool,
    },
    /// Shows viewers the edited scene.
    PutOnAir,
    /// What the previews show in Studio Mode.
    ViewStudio {
        view: StudioView,
    },
    AddScene {
        name: String,
    },
    RenameScene {
        scene: SceneId,
        name: String,
    },
    RemoveScene {
        scene: SceneId,
    },
    /// Adds a copy of a scene, and opens it.
    DuplicateScene {
        scene: SceneId,
    },
    /// Moves a scene one place in the list.
    MoveScene {
        scene: SceneId,
        up: bool,
    },
    /// Moves a scene to a position in the list.
    PlaceScene {
        scene: SceneId,
        index: usize,
    },

    EditLayout {
        layout: Layout,
    },
    SelectItem {
        item: Option<ItemId>,
    },
    /// Selects an item of any scene, and that scene and layout (UX-06).
    ShowItem {
        scene: SceneId,
        item: ItemId,
    },
    AddSource {
        kind: String,
        label: String,
        /// Whether it also goes into the other layout.
        link: bool,
        /// Small in a corner, such as a camera over a game.
        #[serde(default)]
        in_corner: bool,
    },
    /// Shows another scene in this layout (SRC-06).
    ShowScene {
        scene: SceneId,
        /// Whether it also goes into the other layout.
        link: bool,
    },
    AddExisting {
        source: SourceId,
        /// Whether it also goes into the other layout.
        link: bool,
    },
    RemoveItem {
        item: ItemId,
    },
    RemoveSelected,
    Link {
        item: ItemId,
    },
    Unlink {
        item: ItemId,
    },
    /// Moves an item into a group of its layout, or out of its group.
    SetGroup {
        item: ItemId,
        group: Option<ItemId>,
    },
    /// Starts a group with this item.
    AddGroup {
        item: ItemId,
    },
    /// Separates the items of a group.
    Ungroup {
        group: ItemId,
    },
    RenameGroup {
        group: ItemId,
        name: String,
    },
    // These work for items and for groups.
    SetVisible {
        item: ItemId,
        on: bool,
    },
    SetLocked {
        item: ItemId,
        on: bool,
    },
    Reorder {
        item: ItemId,
        to: Move,
    },
    /// Moves an item directly in front of another one, or behind it.
    PlaceBeside {
        item: ItemId,
        other: ItemId,
        in_front: bool,
    },
    SetRect {
        item: ItemId,
        rect: Rect,
    },
    SetCrop {
        item: ItemId,
        crop: Crop,
    },
    SetRotation {
        item: ItemId,
        degrees: f32,
    },
    /// How an item appears, or vanishes if `show` is false (SRC-12). No kind is
    /// at once.
    SetItemTransition {
        item: ItemId,
        show: bool,
        kind: Option<String>,
        duration_ms: u32,
    },
    SetFlip {
        item: ItemId,
        flip: Flip,
    },
    /// Covers the whole picture, and cuts off what does not fit.
    Fill {
        item: ItemId,
    },
    /// Shows the whole source or group, as large as it fits.
    Fit {
        item: ItemId,
    },
    /// Moves an item or a group to the middle of its layout.
    Centre {
        item: ItemId,
    },
    CopyItem {
        item: ItemId,
    },
    CopySelected,
    /// Adds the copied source to the edited layout, or its own copy of it.
    PasteItem {
        separate: bool,
    },
    CopyFilters {
        source: SourceId,
    },
    PasteFilters {
        source: SourceId,
    },
    CopyPlace {
        item: ItemId,
    },
    PastePlace {
        item: ItemId,
    },
    Nudge {
        dx: f32,
        dy: f32,
    },
    CreateVertical {
        replace: bool,
    },
    RenameSource {
        source: SourceId,
        name: String,
    },

    OpenForm {
        source: SourceId,
    },
    OpenFilter {
        source: SourceId,
        filter: FilterId,
    },
    OpenTransition,
    CloseForm,
    SetField {
        name: String,
        value: Value,
    },
    PressField {
        name: String,
    },

    AddFilter {
        source: SourceId,
        kind: String,
        label: String,
    },
    RemoveFilter {
        source: SourceId,
        filter: FilterId,
    },
    MoveFilterUp {
        source: SourceId,
        filter: FilterId,
    },
    SetFilterEnabled {
        source: SourceId,
        filter: FilterId,
        on: bool,
    },
    /// Whether the current scene has its own transition (VID-10).
    SetOwnTransition {
        on: bool,
    },
    SetTransition {
        kind: String,
        duration_ms: u32,
    },

    AddGlobalAudio {
        kind: String,
        label: String,
    },
    RemoveGlobalAudio {
        source: SourceId,
    },
    SetVolume {
        source: SourceId,
        volume: f32,
    },
    SetMuted {
        source: SourceId,
        on: bool,
    },

    SetSyncOffset {
        source: SourceId,
        ms: i32,
    },
    /// Puts a sound on an audio track, from 0, or takes it off (AUD-05).
    SetTrack {
        source: SourceId,
        track: u32,
        on: bool,
    },
    SetMonitored {
        source: SourceId,
        on: bool,
    },

    Undo,
    Redo,

    GoLive,
    EndLive,
    StartStream {
        destination: u64,
    },
    StopStream {
        destination: u64,
    },
    StartRecording,
    StopRecording,
    /// Starts or stops the recording of one layout (ORI-12).
    RecordLayout {
        layout: Layout,
        on: bool,
    },
    /// Pauses or resumes all recordings.
    PauseRecording {
        on: bool,
    },
    /// Continues all recordings in new files (OUT-09).
    SplitRecording,
    /// Marks this moment in all recordings (OUT-10).
    AddChapter {
        #[serde(default)]
        name: String,
    },
    StartReplay,
    StopReplay,
    SaveReplay,
    /// Saves a picture of each layout in use, or of the source with this name.
    TakeScreenshot {
        #[serde(default)]
        name: Option<String>,
    },
    /// Opens a window where the user can click in a source, such as a web page.
    Interact {
        source: SourceId,
    },
    /// Shows this layout in the virtual camera, or the edited one (VID-06).
    StartCamera {
        #[serde(default)]
        layout: Option<Layout>,
    },
    StopCamera,

    /// Opens the browser to sign in to a platform (ACC-01).
    SignIn {
        platform: Platform,
    },
    CancelSignIn,
    SignOut {
        platform: Platform,
    },
    /// Uses an app that the user registered at the platform. An empty ID goes back
    /// to the one of this build.
    SetClient {
        platform: Platform,
        id: String,
        secret: String,
    },
    /// Asks for the upcoming streams (ACC-05, ACC-07).
    LoadUpcoming {
        platform: Platform,
    },
    /// Goes live to an upcoming stream next time, with a new channel if there is
    /// no destination. An entry of Twitch only fills in the form.
    PickUpcoming {
        platform: Platform,
        id: String,
        destination: Option<u64>,
    },
    UnpickUpcoming {
        destination: u64,
    },
    /// What the next streams are about (ACC-06).
    SaveDetails {
        details: StreamDetails,
    },
    SendDetails,
    /// On YouTube. The time is like `2026-12-24T18:00:00Z`.
    ScheduleStream {
        time: String,
    },
    FindCategories {
        platform: Platform,
        text: String,
    },
    LoadChannels,

    SaveSettings {
        settings: Settings,
        /// New stream keys, each with its destination.
        keys: Vec<(u64, String)>,
    },
    SetRecordingFolder {
        folder: PathBuf,
    },
    /// The horizontal output, from a plugin or remote control.
    SetVideo {
        quality: Option<u32>,
        fps: Option<u32>,
    },
    FinishSetup,
    /// Finds settings that this computer keeps up with (UX-01).
    StartHardwareTest,
    /// Ends the test, and uses what it found if it is complete.
    EndHardwareTest {
        apply: bool,
    },
    /// Encodes the current scene for some minutes and counts the lost frames
    /// (LOW-06).
    StartBenchmark {
        minutes: u32,
    },
    /// Stops the test, or forgets its result.
    EndBenchmark,
    /// Uses the next lighter settings from the next stream on (LOW-04).
    UseLighterSettings,
    /// Turns a plugin on or off from the next start on (PLG-04).
    SetPlugin {
        name: String,
        on: bool,
    },
    /// Uses another graphics card from the next start on (LOW-03).
    SetGpu {
        number: u32,
    },
    SetSafeMode {
        on: bool,
    },
    /// Looks for a new version at each start, or not (UX-12).
    LookForUpdates {
        on: bool,
    },
    /// The newest release that the interface found, such as `v1.2.3`.
    FoundRelease {
        name: String,
    },
    /// Changes the colours and the text size (UI-07).
    SetLook(Look),
    /// Shows only the most important parts, in a small window (UI-15).
    SetCompact {
        on: bool,
    },
    SetPanels(Panels),
    /// Measures what each source costs, while the user looks at it (UX-07).
    MeasureCosts {
        on: bool,
    },
    /// Shows a web page, such as a chat, in a dock.
    AddPage {
        name: String,
        address: String,
    },
    RemovePage {
        id: u32,
    },
    /// Keeps the place of the window and the docks for the next start.
    SaveWindow {
        state: String,
    },
    PausePreviews {
        on: bool,
    },
    /// Ignores the mouse and the arrow keys in the previews.
    LockPreviews {
        on: bool,
    },
    /// Goes closer to a place in a preview, or further away. Without a place, to
    /// its middle, and without a layout, in the edited one.
    ZoomPreview {
        #[serde(default)]
        layout: Option<Layout>,
        by: f32,
        #[serde(default)]
        at: Option<(f32, f32)>,
    },
    /// Moves the picture in a preview by physical pixels.
    MovePreview {
        layout: Layout,
        by: (f32, f32),
    },

    /// A plugin wants its data saved.
    SavePlugins,
    OpenCollection {
        name: String,
    },
    /// Writes the open one to a file, for another computer.
    ExportCollection {
        file: PathBuf,
    },
    /// Reads an exported scene collection, or one of OBS Studio (ORI-14, UX-04).
    ImportCollection {
        file: PathBuf,
    },
    /// Reads the `basic.ini` of an OBS Studio profile and the files beside it
    /// (UX-04).
    ImportProfile {
        file: PathBuf,
    },
    OpenProfile {
        name: String,
    },
    /// These two are about the open one.
    RenameCollection {
        name: String,
    },
    RenameProfile {
        name: String,
    },
    /// Without a way back.
    DeleteCollection {
        name: String,
    },
    DeleteProfile {
        name: String,
    },
    /// A plugin asks for the settings and filters of a source.
    OpenNamed {
        name: String,
    },

    /// Sets a shortcut from a key press of Qt, or removes it (UX-02).
    SetHotkey {
        action: Action,
        press: Option<KeyPress>,
    },
    /// Keeps shortcuts from working while the user chooses them.
    PauseHotkeys {
        on: bool,
    },
    /// Reads the log file again (UX-11).
    ReadLog,
    DismissMessage,
}

#[derive(Debug, Deserialize)]
pub struct KeyPress {
    pub key: u32,
    pub modifiers: u32,
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{collections::HashSet, env, fs, path::Path};

    fn repository() -> &'static Path {
        Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
    }

    /// The text of each file in a folder that ends with this.
    fn files(folder: &str, ending: &str) -> Vec<(String, String)> {
        fs::read_dir(repository().join(folder))
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.to_string_lossy().ends_with(ending))
            .map(|path| {
                let text = fs::read_to_string(&path).unwrap();
                (path.to_string_lossy().into(), text)
            })
            .collect()
    }

    /// What stands between two texts, each time.
    fn between<'a>(text: &'a str, start: &'a str, end: &'a str) -> impl Iterator<Item = &'a str> {
        text.split(start)
            .skip(1)
            .filter_map(move |rest| rest.split_once(end).map(|(found, _)| found))
    }

    fn is_known(name: &str) -> bool {
        let error = serde_json::from_str::<Command>(&format!(r#"{{"do":"{name}"}}"#)).err();
        !error.is_some_and(|error| error.to_string().contains("unknown variant"))
    }

    #[test]
    fn knows_each_command_that_the_interface_names() {
        assert!(!is_known("other"));
        let mut count = 0;
        for (file, text) in files("ui", ".qml") {
            for name in
                between(&text, "Backend.run(\"", "\"").chain(between(&text, " run(\"", "\""))
            {
                assert!(is_known(name), "{file}: {name}");
                count += 1;
            }
        }
        for (file, text) in files("bridge", ".cpp") {
            for (start, end) in [("(R\"(", ")\")"), ("(\"do\"), QStringLiteral(\"", "\")")] {
                for found in between(&text, start, end) {
                    if start.starts_with("(R") {
                        let json = found.replace("%1", "1").replace("%2", "2");
                        if json.starts_with(r#"{"do""#) {
                            serde_json::from_str::<Command>(&json)
                                .unwrap_or_else(|error| panic!("{file}: {json}: {error}"));
                            count += 1;
                        }
                    } else {
                        assert!(is_known(found), "{file}: {found}");
                        count += 1;
                    }
                }
            }
        }
        assert!(count > 100, "{count}");
    }

    /// `scripts/test-ui.sh` writes down what each button sent.
    #[test]
    fn reads_what_the_buttons_send() {
        let Some(file) = env::var_os("TWINFRAME_COMMANDS") else {
            return;
        };
        let commands = fs::read_to_string(file).unwrap();
        for command in commands.lines() {
            serde_json::from_str::<Command>(command)
                .unwrap_or_else(|error| panic!("{command}: {error}"));
        }
        assert!(commands.lines().count() > 200);
    }

    /// QML hides a function behind a property with the same name, without a
    /// warning. The menus and system dialogs did nothing because of that.
    #[test]
    fn the_interface_has_each_function_that_is_called() {
        for (file, text) in files("ui", ".qml") {
            let mut names = HashSet::new();
            // What belongs to the outer object is four spaces in.
            for line in text.lines().filter_map(|line| line.strip_prefix("    ")) {
                let mut words = line.split(' ');
                let name = match words.next() {
                    Some("function" | "signal") => words.next(),
                    Some("property") => words.nth(1),
                    Some("readonly" | "required" | "default") => words.nth(2),
                    _ => None,
                };
                let name = name.and_then(|name| name.split(['(', ':']).next());
                if let Some(name) = name.filter(|name| !name.is_empty()) {
                    assert!(names.insert(name), "{file}: {name} is there twice");
                }
            }
        }
        let backend = fs::read_to_string(repository().join("ui/Backend.qml")).unwrap();
        let bridge = fs::read_to_string(repository().join("bridge/main-window.cpp")).unwrap();
        let called: Vec<_> = between(&bridge, "invokeMethod(backend, \"", "\"").collect();
        assert!(called.contains(&"finishPick"));
        for name in called {
            assert!(backend.contains(&format!("    function {name}(")), "{name}");
        }
    }

    #[test]
    fn reads_what_the_interface_sends() {
        let command = |text| serde_json::from_str::<Command>(text);
        assert!(matches!(
            command(r#"{"do":"editLayout","layout":"vertical"}"#),
            Ok(Command::EditLayout {
                layout: Layout::Vertical
            })
        ));
        assert!(matches!(
            command(r#"{"do":"startStream","destination":7}"#),
            Ok(Command::StartStream { destination: 7 })
        ));
        let save = r#"{"do":"saveSettings","settings":{"fps":30},"keys":[[7,"k"]]}"#;
        assert!(matches!(
            command(save),
            Ok(Command::SaveSettings { settings, keys })
                if settings.fps == 30 && keys == [(7, "k".into())]
        ));
        let details = r#"{"do":"saveDetails","details":{"restream_titles":{"7":"Own"}}}"#;
        assert!(matches!(
            command(details),
            Ok(Command::SaveDetails { details }) if details.restream_titles[&7] == "Own"
        ));
        assert!(command(r#"{"do":"other"}"#).is_err());
    }
}
