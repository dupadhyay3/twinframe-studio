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
    property bool itemCopied: false
    // How many.
    property int filtersCopied: 0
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
    // As `Settings::streams`: a channel for both layouts has two.
    readonly property var channels: [].concat(...settings.destinations.map(channel => channel.second_id && (channel.service === "restream" || channel.service === "youtube" && channel.account) ? [channel, Object.assign({}, channel, {
                id: channel.second_id,
                layout: channel.layout === "vertical" ? "horizontal" : "vertical"
            })] : [channel]))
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
    // Whether the mouse changes nothing in them, and how close they look.
    property bool previewsLocked: false
    property var zooms: [1, 1]
    // What viewers see in Studio Mode, or null.
    property var studio: null
    property bool setupDone: true
    property var outputs: []
    // The web pages in docks, and whether this version can show them.
    property var pages: []
    property bool hasBrowser: false
    // Whether a virtual camera is installed.
    property bool hasCamera: false
    property var statistics: ({})
    // What each source costs, or null when it is not measured.
    property var costs: null
    // The long test, or null.
    property var benchmark: null

    // The platforms that the app can sign in to.
    property var accounts: []
    // A build without registered apps has no use for the title and the schedule.
    readonly property bool canSignIn: accounts.some(account => account.isReady || account.account !== null)
    // By platform: whether it is loading, the last problem and the entries.
    property var schedules: ({})
    // By destination: the scheduled stream that Go Live uses.
    property var picked: ({})
    // What the next streams are about.
    property var details: ({})
    // By platform: waiting, done or problem.
    property var sentDetails: ({})
    property bool isScheduling: false
    property var foundCategories: ({})
    property var restreamChannels: null
    property string openedAddress

    property var levels: ({})
    property bool started: false

    readonly property var streams: outputs.filter(output => output.kind === "stream")
    readonly property var recordings: outputs.filter(output => output.kind === "recording")
    readonly property var cameras: outputs.filter(output => output.kind === "camera")
    readonly property var replays: outputs.filter(output => output.kind === "replay")

    // What happens with a layout: live, problem, wanted, noChannel or off.
    function streamsOf(layout: string): string {
        const ids = channels.filter(channel => channel.layout === layout).map(channel => channel.id);
        const here = streams.filter(stream => ids.includes(stream.destination));
        if (here.length > 0) {
            return here.some(stream => stream.state === "running") ? "live" : "problem";
        }
        if (settings.mode !== "both" && settings.mode !== layout) {
            return "off";
        }
        return channels.some(channel => channel.enabled && channel.layout === layout) ? "wanted" : "noChannel";
    }

    // The share of the frames that a stream lost, in percent.
    function lost(stream: var): real {
        return stream.frames > 0 ? 100 * stream.dropped / stream.frames : 0;
    }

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
            mode: "open",
            filter: "",
            alpha: false,
            editable: false,
            files: false,
            checkable: false,
            options: [],
            fields: []
        })

    property var updates: ({
            on: false,
            version: "",
            newVersion: null
        })
    // What came of the last look for updates.
    property string updateCheck
    readonly property string repository: "dupadhyay3/twinframe-studio"

    property var whenPicked: null

    signal command(string json)
    signal previewPlaced(int layout, real x, real y, real width, real height, bool shown)
    signal pageRequested(string name)
    signal menuRequested(string rows)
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

    // Shows a menu at the mouse. Each row has a `text` and what to `run`, or more
    // `rows`; it can be `enabled` or `checked`. A line between rows is null.
    function openMenu(rows: var): void {
        const actions = [];
        const numbered = list => list.map(row => {
                if (row?.run) {
                    actions.push(row.run);
                }
                return row && Object.assign({}, row, row.rows ? {
                    rows: numbered(row.rows)
                } : {
                    number: actions.length
                });
            });
        const described = JSON.stringify(numbered(rows));
        whenPicked = number => actions[number - 1]();
        menuRequested(described);
    }

    // Signing in goes on in the browser.
    onAccountsChanged: {
        const address = accounts.find(account => account.isSigningIn)?.address ?? "";
        if (address !== openedAddress) {
            openedAddress = address;
            if (address !== "") {
                Qt.openUrlExternally(address);
            }
        }
    }

    function openFolder(path: string): void {
        Qt.openUrlExternally(fileUrl(path));
    }

    function fileUrl(path: string): string {
        // Windows paths start with a letter instead of a slash.
        const slashes = path.replace(/\\/g, "/");
        // These would end the path.
        const encoded = encodeURI(slashes).replace(/#/g, "%23").replace(/\?/g, "%3F");
        return "file://" + (slashes.startsWith("/") ? "" : "/") + encoded;
    }

    // Asks GitHub for the newest release (UX-12). Sends nothing about the user.
    function lookForUpdates(): void {
        updateCheck = "Looking";
        const request = new XMLHttpRequest();
        request.onreadystatechange = () => {
            if (request.readyState !== XMLHttpRequest.DONE) {
                return;
            }
            // Without any release, the answer is 404.
            if (request.status !== 200 && request.status !== 404) {
                updateCheck = "Could not look for updates. Check your internet.";
                return;
            }
            const name = request.status === 200 ? JSON.parse(request.responseText).tag_name : "";
            run("foundRelease", {
                name: name
            });
            updateCheck = updates.newVersion ? "" : "This is the newest version.";
        };
        request.open("GET", "https://api.github.com/repos/" + repository + "/releases/latest");
        request.setRequestHeader("Accept", "application/vnd.github+json");
        request.send();
    }

    function openDownloads(): void {
        Qt.openUrlExternally("https://github.com/" + repository + "/releases/latest");
    }

    function exportScenes(): void {
        pick("save", "Scenes (*.json)", collection + ".json", file => run("exportCollection", {
                file: file
            }));
    }

    // What was imported is open now, unless something was wrong with it.
    function importCollection(file: string, then: var): void {
        const before = collection;
        run("importCollection", {
            file: file
        });
        if (collection !== before) {
            then();
        }
    }

    function importScenes(then: var): void {
        pick("open", "Scenes (*.json)", "", file => {
            importCollection(file, then);
        });
    }

    function importFromObs(then: var): void {
        pick("open", "OBS Studio scene collection (*.json)", obsFolder ?? "", file => {
            importCollection(file, then);
        });
    }

    function importProfileFromObs(then: var): void {
        pick("open", "OBS Studio profile (basic.ini)", obsProfileFolder ?? "", file => {
            const before = profile;
            run("importProfile", {
                file: file
            });
            if (profile !== before) {
                then();
            }
        });
    }

    // The functions below are called by the bridge.

    function start(): void {
        started = true;
        if (updates.on) {
            lookForUpdates();
        }
    }

    function openPreviewMenu(): void {
        openMenu(Menus.preview());
    }

    function openPage(name: string): void {
        pageRequested(name);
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

    // What the user chose in a menu or a system dialog.
    function finishPick(value: var): void {
        const then = whenPicked;
        whenPicked = null;
        if (value && then) {
            then(value);
        }
    }
}
