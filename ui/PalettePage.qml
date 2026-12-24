pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

// Finds commands, scenes and sources by name (UX-06).
Sheet {
    id: root

    signal pageRequested(string name)
    signal confirmEndRequested

    readonly property bool isLive: Backend.streams.length > 0
    readonly property bool isRecording: Backend.recordings.length > 0
    readonly property bool isPaused: Backend.recordings.some(recording => recording.state === "paused")

    // Each entry has a label, a detail, other words to search for, and what it
    // does. Some open another page in place of this one.
    readonly property var entries: {
        const send = (name, values) => () => Backend.run(name, values);
        const list = [];
        const add = (label, detail, words, then, opensPage) => list.push({
                label: label,
                detail: detail,
                text: (label + " " + detail + " " + words).toLowerCase(),
                then: then,
                opensPage: opensPage === true
            });
        const addPage = (label, words, name) => add(label, "", words, () => root.pageRequested(name), true);
        for (const scene of Backend.scenes) {
            if (scene.id !== Backend.scene) {
                add(scene.name, Backend.studio ? "Edit this scene" : "Show this scene", "scene switch", send("selectScene", {
                    scene: scene.id
                }));
            }
        }
        for (const place of Backend.places) {
            const isHere = place.scene === Backend.scene;
            add(place.name, "Source in " + place.sceneName + ", " + place.layout + (isHere || Backend.studio ? "" : ". Also shows that scene"), "", send("showItem", {
                scene: place.scene,
                item: place.item
            }));
        }
        if (root.isLive) {
            add("End the stream", "", "stop live", () => root.confirmEndRequested(), true);
        } else {
            add("Go live", "", "start stream", send("goLive"));
        }
        add(root.isRecording ? "Stop recording" : "Start recording", "", "record video", send(root.isRecording ? "stopRecording" : "startRecording"));
        if (root.isRecording) {
            add(root.isPaused ? "Resume recording" : "Pause recording", "", "", send("pauseRecording", {
                on: !root.isPaused
            }));
            add("Continue recording in a new file", "", "split", send("splitRecording"));
            add("Add a chapter to the recording", "", "mark", send("addChapter"));
        }
        if (Backend.replays.length > 0) {
            add("Save the replay", "", "clip", send("saveReplay"));
        }
        add("Save a screenshot", "", "picture image photo", send("takeScreenshot"));
        if (Backend.cameras.length > 0) {
            add("Stop the virtual camera", "", "webcam call", send("stopCamera"));
        } else if (Backend.hasCamera) {
            add("Start the virtual camera", "With the " + Backend.layout + " layout", "webcam call zoom", send("startCamera"));
        }
        add(Backend.studio ? "End Studio Mode" : "Start Studio Mode", "", "preview program", send("setStudio", {
            on: !Backend.studio
        }));
        if (Backend.studio?.changed) {
            add("Put the edited scene on air", "", "studio transition", send("putOnAir"));
        }
        add("Edit the " + (Backend.layout === "horizontal" ? "vertical" : "horizontal") + " layout", "", "switch portrait", send("editLayout", {
            layout: Backend.layout === "horizontal" ? "vertical" : "horizontal"
        }));
        add(Backend.compact ? "End the compact view" : "Compact view", "", "small window mini", send("setCompact", {
            on: !Backend.compact
        }));
        add("Undo", "In the " + Backend.layout + " layout", "back", send("undo"));
        add("Redo", "In the " + Backend.layout + " layout", "again", send("redo"));
        add("Add a scene", "", "new", send("addScene", {
            name: "Scene"
        }));
        addPage("Add a source", "new camera screen picture game", "source");
        addPage("Add a sound to every scene", "new microphone audio desktop", "sound");
        add(Backend.previewsPaused ? "Show the previews" : "Pause the previews", "", "save work", send("pausePreviews", {
            on: !Backend.previewsPaused
        }));
        addPage("Streams and recordings", "outputs start stop one", "outputs");
        if (Backend.canSignIn) {
            addPage("Title and schedule", "stream description category tags thumbnail plan", "details");
        }
        addPage("Settings", "options preferences quality channel key", "settings");
        if (Backend.updates.newVersion) {
            add("Get version " + Backend.updates.newVersion, "Opens the browser", "update download", () => Backend.openDownloads());
        }
        addPage("Keyboard shortcuts", "hotkeys push to talk", "hotkeys");
        addPage("Chat and web pages", "dock browser twitch kick", "pages");
        addPage("Plugins", "obs safe mode", "plugins");
        addPage("Performance", "slow lag processor graphics cost statistics", "performance");
        addPage("Show the log", "problem error report", "log");
        return list;
    }
    readonly property var found: {
        const words = field.text.toLowerCase().split(" ").filter(word => word !== "");
        const matches = root.entries.filter(entry => words.every(word => entry.text.includes(word)));
        // Names that start with the first word come first.
        const starts = entry => words.length > 0 && entry.label.toLowerCase().startsWith(words[0]);
        return matches.filter(starts).concat(matches.filter(entry => !starts(entry)));
    }

    function choose(index: int): void {
        const entry = found[index];
        if (entry) {
            entry.then();
            if (!entry.opensPage) {
                closed();
            }
        }
    }

    title: "Find"
    bodyWidth: Theme.size(640)

    ColumnLayout {
        anchors.fill: parent
        spacing: 12

        Field {
            id: field

            Layout.fillWidth: true
            focus: true
            placeholderText: "A command, scene or source"
            Accessible.name: placeholderText
            onTextChanged: list.currentIndex = 0
            onAccepted: root.choose(list.currentIndex)
            Keys.onUpPressed: list.decrementCurrentIndex()
            Keys.onDownPressed: list.incrementCurrentIndex()
        }

        Caption {
            visible: root.found.length === 0
            text: "Nothing has these words."
            quiet: true
        }

        ListView {
            id: list

            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            model: root.found
            boundsBehavior: Flickable.StopAtBounds
            highlightMoveDuration: 0
            ScrollBar.vertical: ScrollBar {}

            delegate: ListRow {
                id: row

                required property int index
                required property var modelData

                width: ListView.view.width - 14
                isCurrent: ListView.isCurrentItem
                focusPolicy: Qt.NoFocus
                Accessible.name: modelData.label + (modelData.detail ? ", " + modelData.detail : "")
                onClicked: root.choose(index)

                contentItem: RowLayout {
                    spacing: 12

                    Caption {
                        Layout.leftMargin: 8
                        Layout.maximumWidth: row.width * 0.6
                        text: row.modelData.label
                    }

                    Caption {
                        Layout.fillWidth: true
                        text: row.modelData.detail
                        quiet: true
                        rightPadding: 8
                        horizontalAlignment: Text.AlignRight
                    }
                }
            }
        }
    }
}
