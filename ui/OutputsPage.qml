pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

// Starts and stops each stream and recording on its own (ORI-10, ORI-12).
Sheet {
    id: root

    readonly property var rows: Backend.settings.destinations.map(destination => ({
                kind: "stream",
                name: destination.name,
                layout: destination.layout,
                start: ["startStream",
                    {
                        destination: destination.id
                    }
                ],
                stop: ["stopStream",
                    {
                        destination: destination.id
                    }
                ],
                output: Backend.streams.find(output => output.destination === destination.id)
            })).concat(["horizontal", "vertical"].map(layout => ({
                kind: "recording",
                name: "Recording",
                layout: layout,
                start: ["recordLayout",
                    {
                        layout: layout,
                        on: true
                    }
                ],
                stop: ["recordLayout",
                    {
                        layout: layout,
                        on: false
                    }
                ],
                output: Backend.recordings.find(output => output.layout === layout)
            }))).concat((Backend.hasCamera ? ["horizontal", "vertical"] : []).map(layout => ({
                kind: "camera",
                name: "Virtual camera",
                layout: layout,
                start: ["startCamera",
                    {
                        layout: layout
                    }
                ],
                stop: ["stopCamera",
                    {}
                ],
                output: Backend.cameras.find(output => output.layout === layout)
            })))

    function status(output: var): string {
        if (!output) {
            return "Off";
        }
        const names = {
            starting: "Starting",
            running: "On",
            reconnecting: "Reconnecting",
            paused: "Paused",
            stopping: "Stopping",
            stopped: "Off"
        };
        const speed = output.kbps > 0 ? ", " + (output.kbps / 1000).toFixed(1) + " Mbps" : "";
        const dropped = output.dropped > 0 ? ", " + output.dropped + " frames dropped" : "";
        return names[output.state] + speed + dropped;
    }

    title: "Streams and recordings"
    bodyWidth: Theme.size(640)

    ColumnLayout {
        anchors.fill: parent
        spacing: 12

        Caption {
            visible: Backend.settings.destinations.length === 0
            text: "Add a channel in Settings to stream."
            quiet: true
        }

        ListView {
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            // Only the number, so that a row keeps the focus while it changes.
            model: root.rows.length
            spacing: 8
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar {}

            delegate: RowLayout {
                id: row

                required property int index
                readonly property var entry: root.rows[index] ?? {
                    kind: "",
                    name: "",
                    layout: ""
                }
                readonly property bool isOn: entry.output !== undefined
                // The delay still goes out, unless the user stops it again.
                readonly property bool isLateStop: entry.kind === "stream" && entry.output?.state === "stopping" && Backend.settings.delay_seconds > 0
                readonly property string fullName: entry.name + " (" + entry.layout + ")"

                width: ListView.view.width - 14
                spacing: 10

                Rectangle {
                    Layout.preferredWidth: 10
                    Layout.preferredHeight: 10
                    radius: 5
                    color: !row.isOn ? Theme.quiet : row.entry.output.state === "running" ? Theme.live : Theme.warning
                }

                Caption {
                    Layout.fillWidth: true
                    text: row.fullName
                }

                Caption {
                    text: root.status(row.entry.output)
                    quiet: true
                }

                TextButton {
                    Layout.preferredWidth: Theme.size(90)
                    text: row.isLateStop ? "Stop now" : row.isOn ? "Stop" : "Start"
                    colour: row.isOn ? Theme.live : Theme.control
                    enabled: row.entry.output?.state !== "stopping" || row.isLateStop
                    Accessible.name: text + " " + row.fullName
                    onClicked: {
                        const [command, values] = row.isOn ? row.entry.stop : row.entry.start;
                        Backend.run(command, values);
                    }
                }
            }
        }

        Caption {
            Layout.fillWidth: true
            text: Backend.hasCamera ? "To show your scenes in a call, choose \u201cOBS Virtual Camera\u201d as the camera in the other program." : Qt.platform.os === "windows" ? "The virtual camera comes with the installer. The ZIP file does not have it." : Qt.platform.os === "osx" ? "The virtual camera does not work on macOS yet." : "There is no virtual camera on this computer."
            quiet: true
            wrapMode: Text.WordWrap
        }

        RowLayout {
            spacing: 8

            TextButton {
                text: "Open the recordings"
                help: Backend.recordingFolder
                onClicked: Backend.openFolder(Backend.recordingFolder)
            }

            TextButton {
                visible: Backend.recordings.length > 0
                text: "New file"
                help: "Continue recording in a new file, without a gap"
                onClicked: Backend.run("splitRecording")
            }

            TextButton {
                visible: Backend.recordings.length > 0
                text: "Add chapter"
                help: "Mark this moment in the recording, to find it again in a player or editor"
                onClicked: Backend.run("addChapter")
            }
        }
    }
}
