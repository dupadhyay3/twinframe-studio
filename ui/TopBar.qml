import QtQuick
import QtQuick.Layouts

// Go Live, Record and the live status are always visible (UI-05, UI-11).
Rectangle {
    id: root

    readonly property bool isLive: Backend.streams.length > 0
    readonly property bool isEnding: isLive && Backend.streams.every(stream => stream.state === "stopping")
    readonly property bool isRecording: Backend.recordings.length > 0
    readonly property bool isPaused: Backend.recordings.some(recording => recording.state === "paused")
    readonly property bool isNarrow: width < Theme.size(1000)

    signal settingsRequested
    signal confirmEndRequested
    signal outputsRequested
    signal detailsRequested

    function duration(outputs: var): string {
        const seconds = Math.max(0, ...outputs.map(output => output.seconds));
        const two = number => String(number).padStart(2, "0");
        return Math.floor(seconds / 3600) + ":" + two(Math.floor(seconds / 60) % 60) + ":" + two(seconds % 60);
    }

    function streamStatus(): string {
        if (!isLive) {
            return "Not live";
        }
        if (Backend.streams.some(stream => stream.state === "reconnecting")) {
            return "Reconnecting";
        }
        if (Backend.streams.every(stream => stream.state === "starting")) {
            return "Connecting";
        }
        if (isEnding) {
            return "Ending";
        }
        return "Live " + duration(Backend.streams);
    }

    function streamDetails(): string {
        const kbps = Backend.streams.reduce((sum, stream) => sum + stream.kbps, 0);
        const dropped = Backend.streams.reduce((sum, stream) => sum + stream.dropped, 0);
        return (kbps / 1000).toFixed(1) + " Mbps, " + dropped + " dropped";
    }

    implicitHeight: Theme.size(56)
    color: Theme.panel

    RowLayout {
        anchors.fill: parent
        anchors.leftMargin: 14
        anchors.rightMargin: 12
        spacing: 10

        Rectangle {
            Layout.preferredWidth: 10
            Layout.preferredHeight: 10
            radius: 5
            color: !root.isLive ? Theme.quiet : Backend.streams.some(stream => stream.state !== "running") ? Theme.warning : Theme.live
        }

        ColumnLayout {
            spacing: 0

            Caption {
                text: root.streamStatus()
                font.weight: Font.DemiBold
                Accessible.role: Accessible.StaticText
                Accessible.name: "Stream status: " + text
            }

            Caption {
                visible: root.isLive
                text: root.streamDetails()
                quiet: true
                font.pixelSize: Theme.small
            }
        }

        Caption {
            visible: root.isRecording
            Layout.leftMargin: 8
            text: (root.isPaused ? "Paused " : Backend.compact ? "" : "Recording ") + root.duration(Backend.recordings)
            color: root.isPaused ? Theme.warning : Theme.live
        }

        IconButton {
            visible: root.isRecording
            iconName: root.isPaused ? "resume" : "pause"
            help: root.isPaused ? "Resume recording" : "Pause recording"
            onClicked: Backend.run("pauseRecording", {
                on: !root.isPaused
            })
        }

        Item {
            Layout.fillWidth: true
        }

        TextButton {
            visible: Backend.replays.length > 0
            text: root.isNarrow ? "" : "Save replay"
            help: "Save the last moments to a file"
            iconName: "replay"
            onClicked: Backend.run("saveReplay")
        }

        TextButton {
            visible: Backend.settings.replay_seconds > 0 && !Backend.compact
            text: Backend.replays.length > 0 ? "Stop replay" : "Start replay"
            onClicked: Backend.run(Backend.replays.length > 0 ? "stopReplay" : "startReplay")
        }

        TextButton {
            objectName: "record"
            text: root.isRecording ? (Backend.compact ? "Stop" : "Stop recording") : "Record"
            help: root.isRecording ? "Stop recording" : ""
            enabled: !Backend.recordings.some(recording => recording.state === "stopping")
            onClicked: Backend.run(root.isRecording ? "stopRecording" : "startRecording")
        }

        TextButton {
            text: !root.isLive ? "Go Live" : root.isEnding ? "End now" : "End stream"
            colour: root.isLive ? Theme.live : Theme.accent
            onClicked: root.isLive ? root.confirmEndRequested() : Backend.run("goLive")
        }

        TextButton {
            visible: !Backend.compact && Backend.canSignIn
            iconName: "edit"
            text: root.isNarrow ? "" : "Title and schedule"
            help: "Set what your stream is about, and pick a scheduled stream"
            onClicked: root.detailsRequested()
        }

        TextButton {
            visible: !Backend.compact
            text: root.isNarrow ? "Outputs" : "Streams and recordings"
            help: "Start and stop each stream and recording on its own"
            onClicked: root.outputsRequested()
        }

        IconButton {
            visible: !Backend.compact
            iconName: "settings"
            help: "Settings"
            onClicked: root.settingsRequested()
        }
    }
}
