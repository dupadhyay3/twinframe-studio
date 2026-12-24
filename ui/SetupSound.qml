pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts

// The microphone and the sound of the computer, chosen once for every scene and
// both layouts (AUD-10).
ColumnLayout {
    id: root

    property bool active: false

    onActiveChanged: {
        if (!active) {
            Backend.run("closeForm");
        }
    }

    spacing: 10

    Caption {
        Layout.fillWidth: true
        text: "Choose your sound once. Horizontal, vertical and every scene use it."
        wrapMode: Text.WordWrap
    }

    Repeater {
        model: Backend.choices.filter(choice => ["Microphone", "Desktop audio"].includes(choice.label))

        ColumnLayout {
            id: row

            required property var modelData
            readonly property var sound: Backend.mixer.find(sound => sound.everywhere && sound.kind === modelData.kind) ?? null
            readonly property real peak: sound ? Backend.levels[sound.source] ?? -60 : -60
            readonly property var device: sound && Backend.form?.source === sound.source ? Backend.form.fields.find(field => field.name === "device_id") ?? null : null

            Layout.fillWidth: true
            spacing: 6

            RowLayout {
                Layout.fillWidth: true
                spacing: 12

                Check {
                    text: row.modelData.label
                    checked: row.sound !== null
                    enabled: row.sound !== null || !Backend.globalAudioFull
                    onToggled: {
                        if (row.sound) {
                            Backend.run("removeGlobalAudio", {
                                source: row.sound.source
                            });
                        } else {
                            Backend.run("addGlobalAudio", {
                                kind: row.modelData.kind,
                                label: row.modelData.label
                            });
                        }
                    }
                }

                // Moves when there is sound.
                Rectangle {
                    opacity: row.sound ? 1 : 0
                    Layout.fillWidth: true
                    Layout.preferredHeight: 6
                    radius: 3
                    color: Theme.line

                    Rectangle {
                        width: parent.width * (1 + row.peak / 60)
                        height: parent.height
                        radius: 3
                        color: Theme.good
                    }
                }

                TextButton {
                    visible: row.sound !== null && row.device === null
                    text: "Choose device"
                    onClicked: Backend.run("openForm", {
                        source: row.sound.source
                    })
                }
            }

            PropertyRow {
                visible: row.device !== null
                Layout.fillWidth: true
                field: row.device ?? Backend.noField
            }
        }
    }
}
