pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

// One audio mix for both layouts (ORI-08, AUD-01, AUD-10).
Section {
    id: root

    signal addRequested

    title: "Audio"
    actions: IconButton {
        iconName: "add"
        help: "Add a microphone or other sound to every scene"
        enabled: !Backend.globalAudioFull
        onClicked: root.addRequested()
    }

    Caption {
        anchors.fill: parent
        anchors.margins: 4
        visible: Backend.mixer.length === 0
        text: "No sound yet. Add your microphone or desktop audio here once: it is in every scene, horizontal and vertical."
        quiet: true
        wrapMode: Text.WordWrap
        verticalAlignment: Text.AlignTop
    }

    RowLayout {
        id: warning

        readonly property var twin: Backend.mixer.find(sound => sound.sameAs !== null) ?? null

        anchors.left: parent.left
        anchors.right: parent.right
        visible: twin !== null
        height: visible ? implicitHeight : 0
        spacing: 8

        Caption {
            Layout.fillWidth: true
            text: warning.twin ? "\u201c" + warning.twin.name + "\u201d is the same sound as \u201c" + warning.twin.sameAs + "\u201d, so viewers hear it twice." : ""
            color: Theme.warning
            wrapMode: Text.WordWrap
        }

        TextButton {
            text: "Mute one"
            onClicked: Backend.run("setMuted", {
                source: warning.twin.source,
                on: true
            })
        }
    }

    ListView {
        anchors.fill: parent
        anchors.topMargin: warning.height
        clip: true
        model: Backend.mixer.length
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ScrollBar {}

        delegate: Item {
            id: strip

            required property int index
            readonly property var sound: Backend.mixer[index] ?? {
                source: 0,
                name: "",
                volume: 1,
                muted: false,
                talkKey: null,
                everywhere: false,
                sameAs: null
            }
            readonly property real peak: Backend.levels[sound.source] ?? -60

            width: ListView.view.width
            height: Theme.size(40)

            RowLayout {
                anchors.fill: parent
                anchors.rightMargin: 8
                spacing: 6

                IconButton {
                    iconName: strip.sound.muted ? "muted" : "sound"
                    help: (strip.sound.muted ? "Unmute " : "Mute ") + strip.sound.name
                    colour: strip.sound.muted ? Theme.liveText : Theme.text
                    onClicked: Backend.run("setMuted", {
                        source: strip.sound.source,
                        on: !strip.sound.muted
                    })
                }

                // The level is always there, however narrow the window is.
                ColumnLayout {
                    Layout.fillWidth: true
                    // Not the width of the name, so that the columns are in line.
                    Layout.preferredWidth: 1
                    Layout.minimumWidth: Theme.size(70)
                    spacing: 5

                    Caption {
                        Layout.fillWidth: true
                        text: strip.sound.talkKey ? strip.sound.name + " (hold " + strip.sound.talkKey + ")" : strip.sound.name
                    }

                    Rectangle {
                        objectName: "level"
                        Layout.fillWidth: true
                        Layout.preferredHeight: 6
                        radius: 3
                        color: Theme.window

                        Rectangle {
                            width: parent.width * (1 + strip.peak / 60)
                            height: parent.height
                            radius: 3
                            color: strip.sound.muted ? Theme.quiet : strip.peak > -6 ? Theme.live : strip.peak > -18 ? Theme.warning : Theme.good
                        }
                    }
                }

                Bar {
                    id: slider

                    // The ear hears a cubed scale as even steps.
                    Layout.minimumWidth: 40
                    Layout.preferredWidth: Math.min(Theme.size(160), strip.width / 4)
                    value: Math.cbrt(strip.sound.volume)
                    stepSize: 0.01
                    Accessible.name: "Volume of " + strip.sound.name
                    onMoved: Backend.run("setVolume", {
                        source: strip.sound.source,
                        volume: Math.min(1, value ** 3)
                    })
                }

                Caption {
                    visible: strip.width >= Theme.size(330)
                    Layout.preferredWidth: Theme.size(62)
                    text: strip.sound.volume > 0 ? (20 * Math.log10(strip.sound.volume)).toFixed(1) + " dB" : "Off"
                    quiet: true
                    horizontalAlignment: Text.AlignRight
                }

                IconButton {
                    // Keeps the columns in line where there is room.
                    visible: strip.sound.everywhere || strip.width >= Theme.size(330)
                    enabled: strip.sound.everywhere
                    opacity: strip.sound.everywhere ? 1 : 0
                    iconName: "remove"
                    help: "Remove " + strip.sound.name
                    onClicked: Backend.run("removeGlobalAudio", {
                        source: strip.sound.source
                    })
                }

                IconButton {
                    iconName: "settings"
                    help: "Settings of " + strip.sound.name
                    onClicked: Backend.run("openForm", {
                        source: strip.sound.source
                    })
                }
            }
        }
    }
}
