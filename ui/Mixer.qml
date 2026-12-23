pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

// One audio mix for both layouts (ORI-08, AUD-01).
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
        text: "No sound yet. Add a microphone or desktop audio here to hear it in every scene."
        quiet: true
        wrapMode: Text.WordWrap
        verticalAlignment: Text.AlignTop
    }

    ListView {
        anchors.fill: parent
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
                everywhere: false
            }
            readonly property real peak: Backend.levels[sound.source] ?? -60

            width: ListView.view.width
            height: 40

            RowLayout {
                anchors.fill: parent
                anchors.rightMargin: 8
                spacing: 6

                IconButton {
                    iconName: strip.sound.muted ? "muted" : "sound"
                    help: (strip.sound.muted ? "Unmute " : "Mute ") + strip.sound.name
                    colour: strip.sound.muted ? Theme.live : Theme.text
                    onClicked: Backend.run("setMuted", {
                        source: strip.sound.source,
                        on: !strip.sound.muted
                    })
                }

                Caption {
                    Layout.preferredWidth: Theme.size(120)
                    text: strip.sound.talkKey ? strip.sound.name + " (hold " + strip.sound.talkKey + ")" : strip.sound.name
                }

                Rectangle {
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

                Bar {
                    id: slider

                    // The ear hears a cubed scale as even steps.
                    Layout.preferredWidth: Theme.size(130)
                    value: Math.cbrt(strip.sound.volume)
                    stepSize: 0.01
                    Accessible.name: "Volume of " + strip.sound.name
                    onMoved: Backend.run("setVolume", {
                        source: strip.sound.source,
                        volume: Math.min(1, value ** 3)
                    })
                }

                Caption {
                    Layout.preferredWidth: Theme.size(56)
                    text: strip.sound.volume > 0 ? (20 * Math.log10(strip.sound.volume)).toFixed(1) + " dB" : "Off"
                    quiet: true
                    horizontalAlignment: Text.AlignRight
                }

                IconButton {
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
