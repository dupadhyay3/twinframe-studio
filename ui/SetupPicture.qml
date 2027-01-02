pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts

// The screen, the game and the camera of a first scene (UI-02).
ColumnLayout {
    id: root

    // Where they go.
    required property string mode
    readonly property var screens: ["Screen or window", "Screen, window or app", "Display"]
    readonly property var rows: {
        const find = label => Backend.choices.find(choice => choice.category === "capture" && choice.label === label);
        const screen = screens.map(find).find(choice => choice);
        return [[screen, "My screen"], [find("Game"), "My game"], [find("Camera"), "My camera"]].filter(([choice]) => choice).map(([choice, label]) => ({
                    choice: choice,
                    label: label,
                    isCamera: choice.label === "Camera"
                }));
    }

    function add(row: var): void {
        const layout = mode === "vertical" ? "vertical" : "horizontal";
        if (Backend.layout !== layout) {
            Backend.run("editLayout", {
                layout: layout
            });
        }
        Backend.run("addSource", {
            kind: row.choice.kind,
            label: row.choice.label,
            link: mode === "both",
            // Over the screen, and not in place of it.
            inCorner: row.isCamera
        });
    }

    function remove(source: int): void {
        for (const place of Backend.places.filter(place => place.scene === Backend.scene && place.source === source)) {
            Backend.run("removeItem", {
                item: place.item
            });
        }
    }

    spacing: 10

    Caption {
        Layout.fillWidth: true
        text: "Choose what viewers see."
        wrapMode: Text.WordWrap
    }

    Repeater {
        model: root.rows

        ColumnLayout {
            id: row

            required property var modelData
            readonly property var item: Backend.items.find(item => item.kind === modelData.choice.kind) ?? null
            // Which screen or camera. The desktop asks that itself on some systems.
            readonly property var device: item && Backend.form?.source === item.source ? Backend.form.fields.find(field => ["list", "button"].includes(field.kind)) ?? null : null

            Layout.fillWidth: true
            spacing: 6

            RowLayout {
                Layout.fillWidth: true
                spacing: 12

                Check {
                    Layout.fillWidth: true
                    text: row.modelData.label
                    checked: row.item !== null
                    onToggled: row.item ? root.remove(row.item.source) : root.add(row.modelData)
                }

                TextButton {
                    visible: row.item !== null && row.device === null
                    text: "Choose which"
                    Accessible.name: text + ": " + row.modelData.label
                    onClicked: Backend.run("selectItem", {
                        item: row.item.id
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
