pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

// How the computer copes (UX-10). Opens the details.
AbstractButton {
    id: root

    property bool canOpen: true

    readonly property var numbers: Backend.statistics
    readonly property bool isWide: width >= Theme.size(560)

    signal opened
    signal streamsRequested

    function share(part: var, all: var): string {
        return all > 0 ? (100 * part / all).toFixed(1) + "%" : "0%";
    }

    function streamState(stream: var): string {
        if (stream.state !== "running") {
            return ({
                    starting: "connecting",
                    reconnecting: "reconnecting",
                    stopping: "ending"
                })[stream.state] ?? "";
        }
        const lost = Backend.lost(stream);
        return (stream.kbps / 1000).toFixed(1) + " Mbps" + (lost >= 0.05 ? ", " + lost.toFixed(1) + "% dropped" : "");
    }

    implicitHeight: Theme.size(26)
    enabled: canOpen
    leftPadding: 14
    rightPadding: 14
    Accessible.name: "Performance"
    ToolTip.visible: hovered
    ToolTip.text: "Show what each source costs"
    ToolTip.delay: 600
    Keys.onReturnPressed: clicked()
    onClicked: opened()

    background: Rectangle {
        color: root.hovered ? Theme.control : Theme.panel
        border.width: root.visualFocus ? 2 : 0
        border.color: Theme.text
    }

    contentItem: RowLayout {
        spacing: 20

        Item {
            visible: !root.isWide
            Layout.fillWidth: true
        }

        Caption {
            visible: root.isWide && Backend.streams.length === 0
            Layout.fillWidth: true
            text: "Scenes: " + Backend.collection + "   Profile: " + Backend.profile
            quiet: true
            font.pixelSize: Theme.small
        }

        // How each stream does (UI-05, ORI-11).
        AbstractButton {
            id: streams

            visible: root.isWide && Backend.streams.length > 0
            Layout.fillWidth: true
            Layout.fillHeight: true
            Accessible.name: "Streams: " + Backend.streams.map(stream => stream.name + " " + root.streamState(stream)).join(", ")
            ToolTip.visible: hovered
            ToolTip.text: "Start and stop each stream on its own"
            ToolTip.delay: 600
            Keys.onReturnPressed: clicked()
            onClicked: root.streamsRequested()

            background: Rectangle {
                color: "transparent"
                border.width: streams.visualFocus ? 2 : 0
                border.color: Theme.text
            }

            contentItem: RowLayout {
                spacing: 6

                Repeater {
                    // Only the number, because the values change each second.
                    model: Backend.streams.length

                    RowLayout {
                        id: stream

                        required property int index
                        readonly property var output: Backend.streams[index] ?? {
                            name: "",
                            state: "",
                            kbps: 0,
                            dropped: 0,
                            frames: 0
                        }

                        Layout.fillWidth: true
                        Layout.maximumWidth: implicitWidth
                        Layout.rightMargin: 10
                        spacing: 6

                        Rectangle {
                            Layout.preferredWidth: 8
                            Layout.preferredHeight: 8
                            radius: 4
                            color: stream.output.state !== "running" || Backend.lost(stream.output) >= 1 ? Theme.warning : Theme.good
                        }

                        Caption {
                            Layout.fillWidth: true
                            text: stream.output.name + " " + root.streamState(stream.output)
                            font.pixelSize: Theme.small
                        }
                    }
                }

                Item {
                    Layout.fillWidth: true
                    Layout.preferredWidth: 0
                }
            }
        }

        AbstractButton {
            id: update

            visible: Backend.updates.newVersion !== null
            text: "Version " + Backend.updates.newVersion + " is available"
            Accessible.name: text
            Keys.onReturnPressed: clicked()
            onClicked: Backend.openDownloads()

            contentItem: Caption {
                text: update.text
                color: Theme.accentText
                font.pixelSize: Theme.small
                font.underline: update.hovered || update.visualFocus
            }
        }

        Caption {
            visible: (root.numbers.diskFreeGb ?? null) !== null && (root.isWide || root.numbers.diskFreeGb < 3)
            text: root.numbers.diskFreeGb + " GB free"
            color: root.numbers.diskFreeGb < 3 ? Theme.warning : Theme.quiet
            font.pixelSize: Theme.small
            Accessible.name: text + " on the disk with the recordings"
        }

        Caption {
            visible: root.width >= Theme.size(880)
            text: "Processor " + (root.numbers.cpu ?? 0).toFixed(0) + "%"
            quiet: true
            font.pixelSize: Theme.small
        }

        Caption {
            visible: root.width >= Theme.size(880)
            text: "Memory " + (root.numbers.memoryMb ?? 0) + " MB"
            quiet: true
            font.pixelSize: Theme.small
        }

        Caption {
            visible: root.isWide || !update.visible
            text: "Late frames " + root.share(root.numbers.lagged, root.numbers.drawn)
            quiet: true
            font.pixelSize: Theme.small
        }

        Caption {
            visible: root.isWide || !update.visible
            text: "Skipped frames " + root.share(root.numbers.skipped, root.numbers.encoded)
            quiet: true
            font.pixelSize: Theme.small
        }
    }
}
