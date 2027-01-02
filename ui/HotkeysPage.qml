pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

// Keys that also work while a game is in front (UX-02, AUD-08).
Sheet {
    id: root

    // The row that waits for a key, or -1.
    property int waiting: -1

    // What else has the keys of a row. Both would happen.
    function others(index: int): string {
        const all = Backend.hotkeys;
        const keys = all[index]?.keys;
        return keys ? all.filter((row, i) => i !== index && row.keys === keys).map(row => "\u201c" + (row.group === "Stream and recording" ? "" : row.group + ": ") + row.label + "\u201d").join(", ") : "";
    }

    function set(index: int, press: var): void {
        Backend.run("setHotkey", {
            action: Backend.hotkeys[index].action,
            press: press
        });
    }

    // Until the page closes, because a new shortcut would otherwise work at once,
    // while its key is still down.
    Component.onCompleted: Backend.run("pauseHotkeys", {
        on: true
    })
    Component.onDestruction: Backend.run("pauseHotkeys", {
        on: false
    })

    title: "Keyboard shortcuts"
    bodyWidth: Theme.size(640)

    ColumnLayout {
        anchors.fill: parent
        spacing: 12

        Caption {
            Layout.fillWidth: true
            text: "These keys also work while another app is in front. They are off while this page is open. Choose keys that your games do not use." + (Qt.platform.os === "osx" ? " macOS asks you to allow this under Privacy & Security, Accessibility." : "")
            quiet: true
            wrapMode: Text.WordWrap
        }

        ListView {
            id: list

            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            model: Backend.hotkeys.length
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar {}

            delegate: ColumnLayout {
                id: row

                required property int index
                readonly property var entry: Backend.hotkeys[index] ?? {
                    group: "",
                    label: "",
                    keys: null
                }
                readonly property bool isWaiting: root.waiting === index
                readonly property bool startsGroup: index === 0 || Backend.hotkeys[index - 1]?.group !== entry.group

                width: ListView.view.width - 14
                spacing: 4

                Caption {
                    visible: row.startsGroup
                    Layout.topMargin: row.index === 0 ? 0 : 14
                    text: row.entry.group
                    font.weight: Font.DemiBold
                }

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 8

                    Caption {
                        Layout.fillWidth: true
                        text: row.entry.label
                    }

                    TextButton {
                        id: button

                        Layout.preferredWidth: Theme.size(190)
                        text: row.isWaiting ? "Press a key" : row.entry.keys ?? "Choose"
                        colour: row.isWaiting ? Theme.accent : Theme.control
                        takesKeys: row.isWaiting
                        Accessible.name: row.entry.label + ": " + text
                        onClicked: {
                            root.waiting = row.index;
                            forceActiveFocus();
                        }
                        onActiveFocusChanged: {
                            if (!activeFocus && row.isWaiting) {
                                root.waiting = -1;
                            }
                        }

                        // Goes before the keys that press a button.
                        Keys.priority: Keys.BeforeItem
                        Keys.onShortcutOverride: event => event.accepted = row.isWaiting
                        Keys.onPressed: event => {
                            if (!row.isWaiting) {
                                return;
                            }
                            event.accepted = true;
                            if ([Qt.Key_Shift, Qt.Key_Control, Qt.Key_Alt, Qt.Key_Meta, Qt.Key_AltGr].includes(event.key)) {
                                return;
                            }
                            if (event.key !== Qt.Key_Escape) {
                                root.set(row.index, {
                                    key: event.key,
                                    modifiers: event.modifiers
                                });
                            }
                            root.waiting = -1;
                        }
                    }

                    IconButton {
                        enabled: row.entry.keys !== null
                        opacity: enabled ? 1 : 0
                        iconName: "remove"
                        help: "Remove this shortcut"
                        onClicked: root.set(row.index, null)
                    }
                }

                Caption {
                    readonly property string others: root.others(row.index)

                    visible: others !== ""
                    Layout.fillWidth: true
                    text: "Also used for " + others + ". The keys do both."
                    color: Theme.warning
                    font.pixelSize: Theme.small
                    wrapMode: Text.WordWrap
                }
            }
        }
    }
}
