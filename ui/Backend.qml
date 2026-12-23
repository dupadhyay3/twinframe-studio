pragma Singleton

import QtQuick

// The link with Rust. `state` has the values of crates/app/src/state.rs, and
// `run` sends the commands of crates/app/src/command.rs.
QtObject {
    id: root

    property var scenes: []
    property int scene: 0
    property string layout: "horizontal"
    property var items: []
    property var groups: []
    // Every source in every layout of every scene.
    property var places: []
    property bool placeCopied: false
    property var selected: null
    property var existing: []
    property var showableScenes: []
    property var mixer: []
    property bool verticalEmpty: true
    property bool horizontalEmpty: true
    property bool canUndo: false
    property bool canRedo: false
    property var message: null
    property var form: null
    property var formValues: ({})
    property var about: null
    property var transition: ({
            kind: "",
            durationMs: 300,
            choices: [],
            own: false,
            isCut: false,
            hasForm: false
        })
    // The ways in which a source can appear or vanish.
    property var itemTransitions: []
    property var savedKeys: []
    property var settings: ({
            mode: "horizontal",
            destinations: []
        })
    property var choices: []
    property bool globalAudioFull: false
    property string recordingFolder: ""
    property var collections: []
    property string collection: ""
    // Where OBS Studio keeps its scene collections, or null.
    property var obsFolder: null
    property var obsProfileFolder: null
    property var profiles: []
    property string profile: ""
    property var hotkeys: []
    property string log: ""
    property string logFolder: ""
    property var plugins: []
    // Where new plugins belong, or null.
    property var pluginFolder: null
    property var gpus: []
    property int gpu: 0
    property bool safeMode: false
    // A small window with only the preview, the sound and the main buttons.
    property bool compact: false
    // The sizes of the panels, or 0 for the usual ones.
    property var panels: ({
            left: 0,
            right: 0,
            scenes: 0,
            mixer: 0
        })
    property var look: ({
            theme: "dark",
            textPercent: 100
        })
    // The test of the computer, or null.
    property var hardwareTest: null
    property bool previewsPaused: false
    // What viewers see in Studio Mode, or null.
    property var studio: null
    property bool setupDone: true
    property var outputs: []
    // Whether a virtual camera is installed.
    property bool hasCamera: false
    property var statistics: ({})
    // What each source costs, or null when it is not measured.
    property var costs: null
    // The long test, or null.
    property var benchmark: null

    property var levels: ({})
    property bool started: false

    readonly property var streams: outputs.filter(output => output.kind === "stream")
    readonly property var recordings: outputs.filter(output => output.kind === "recording")
    readonly property var cameras: outputs.filter(output => output.kind === "camera")
    readonly property var replays: outputs.filter(output => output.kind === "replay")

    // Stands in for a form row while the form changes.
    readonly property var noField: ({
            kind: "",
            name: "",
            label: "",
            help: "",
            enabled: false,
            min: 0,
            max: 0,
            step: 1,
            suffix: "",
            options: [],
            fields: []
        })

    property var whenPicked: null

    signal command(string json)
    signal previewPlaced(int layout, real x, real y, real width, real height, bool shown)
    signal paletteRequested
    signal pickRequested(string mode, string filter, string current)

    function run(name: string, values: var): void {
        command(JSON.stringify(Object.assign({
            do: name
        }, values ?? {})));
    }

    // Opens a system dialog and calls `then` with the choice, unless the user
    // cancels. `mode` is open, save, folder, colour or font.
    function pick(mode: string, filter: string, current: string, then: var): void {
        whenPicked = then;
        pickRequested(mode, filter, current);
    }

    function openFolder(path: string): void {
        // Windows paths start with a letter instead of a slash.
        Qt.openUrlExternally("file://" + (path.startsWith("/") ? "" : "/") + encodeURI(path.replace(/\\/g, "/")));
    }

    function importFromObs(then: var): void {
        pick("open", "OBS Studio scene collection (*.json)", obsFolder ?? "", file => {
            run("importCollection", {
                file: file
            });
            then();
        });
    }

    function importProfileFromObs(then: var): void {
        pick("open", "OBS Studio profile (basic.ini)", obsProfileFolder ?? "", file => {
            run("importProfile", {
                file: file
            });
            then();
        });
    }

    // The functions below are called by the bridge.

    function start(): void {
        started = true;
    }

    function openPalette(): void {
        paletteRequested();
    }

    function receive(json: string): void {
        const changes = JSON.parse(json);
        for (const key in changes) {
            root[key] = changes[key];
        }
    }

    function receiveLevels(json: string): void {
        levels = JSON.parse(json);
    }

    function picked(value: var): void {
        const then = whenPicked;
        whenPicked = null;
        if (value && then) {
            then(value);
        }
    }
}
