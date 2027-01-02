import QtQuick
import QtQuick.Layouts

// Go Live, Record and the live status are always visible (UI-05, UI-11).
Rectangle {
    id: root

    readonly property bool isLive: Backend.streams.length > 0
    readonly property bool isEnding: isLive && Backend.streams.every(stream => stream.state === "stopping")
    readonly property bool isRecording: Backend.recordings.length > 0
    readonly property bool isPaused: Backend.recordings.some(recording => recording.state === "paused")
    readonly property bool isBusy: isLive || isRecording || Backend.replays.length > 0
    // What is left out in less and less room is also in the search for everything.
    readonly property bool isNarrow: width < Theme.size(isBusy ? 1180 : 1000)
    readonly property bool isTight: width < Theme.size(940)
    readonly property bool isSmall: width < Theme.size(620)
    readonly property bool isTiny: width < Theme.size(440)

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
        // One that has trouble is named below, while the others go on.
        if (!Backend.streams.some(stream => stream.state === "running") && Backend.streams.some(stream => stream.state === "reconnecting")) {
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

    readonly property var troubled: Backend.streams.length > 1 ? Backend.streams.find(stream => stream.state === "reconnecting") ?? null : null
    readonly property real lost: Math.max(0, ...Backend.streams.map(stream => Backend.lost(stream)))

    function streamDetails(): string {
        if (troubled) {
            return troubled.name + " is reconnecting";
        }
        const kbps = Backend.streams.reduce((sum, stream) => sum + stream.kbps, 0);
        return (kbps / 1000).toFixed(1) + " Mbps, " + lost.toFixed(1) + "% dropped";
    }

    implicitHeight: Theme.size(56)
    color: Theme.panel

    RowLayout {
        anchors.fill: parent
        anchors.leftMargin: 14
        anchors.rightMargin: 12
        spacing: root.isTight ? 6 : 10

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
                visible: root.isLive && !root.isSmall
                text: root.streamDetails()
                color: root.lost >= 5 ? Theme.liveText : root.troubled || root.lost >= 1 ? Theme.warning : Theme.quiet
                font.pixelSize: Theme.small
            }
        }

        Caption {
            visible: root.isRecording
            Layout.leftMargin: 8
            text: (root.isPaused && !root.isTiny ? "Paused " : root.isTiny ? "" : root.isTight ? "REC " : "Recording ") + root.duration(Backend.recordings)
            color: root.isPaused ? Theme.warning : Theme.liveText
        }

        IconButton {
            visible: root.isRecording && root.width >= Theme.size(660)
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
            visible: Backend.replays.length > 0 && !root.isTiny
            text: root.isNarrow ? "" : "Save replay"
            help: "Save the last moments to a file"
            iconName: "replay"
            onClicked: Backend.run("saveReplay")
        }

        TextButton {
            visible: Backend.settings.replay_seconds > 0 && !root.isTight
            text: Backend.replays.length > 0 ? "Stop replay" : "Start replay"
            onClicked: Backend.run(Backend.replays.length > 0 ? "stopReplay" : "startReplay")
        }

        TextButton {
            visible: !Backend.compact && !root.isSmall && Backend.canSignIn
            iconName: "edit"
            text: root.isNarrow ? "" : "Title and schedule"
            help: "Set what your stream is about, and pick a scheduled stream"
            onClicked: root.detailsRequested()
        }

        TextButton {
            visible: !Backend.compact && !root.isSmall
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

        TextButton {
            objectName: "record"
            iconName: root.isRecording || root.isTiny ? "" : "record"
            iconColour: Theme.liveText
            text: root.isRecording ? (root.isSmall ? "Stop" : root.isTight ? "Stop REC" : "Stop recording") : "Record"
            help: root.isRecording ? "Stop recording" : ""
            enabled: Backend.setupDone && !Backend.recordings.some(recording => recording.state === "stopping")
            onClicked: Backend.run(root.isRecording ? "stopRecording" : "startRecording")
        }

        TextButton {
            text: !root.isLive ? "Go Live" : root.isEnding ? "End now" : root.isTiny ? "End" : "End stream"
            colour: root.isLive ? Theme.live : Theme.accent
            // Nothing to show yet during the first setup.
            enabled: Backend.setupDone
            onClicked: root.isLive ? root.confirmEndRequested() : Backend.run("goLive")
        }
    }
}
