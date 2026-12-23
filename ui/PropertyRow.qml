pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

// One row of a form that a plugin describes. See `field` in
// crates/app/src/state.rs.
Loader {
    id: root

    required property var field
    readonly property var value: Backend.formValues[field.name]

    function set(value: var): void {
        Backend.run("setField", {
            name: field.name,
            value: value
        });
    }

    // Colours are 0xAABBGGRR numbers in OBS.
    function toColour(number: var): string {
        const text = (Number(number ?? 0) >>> 0).toString(16).padStart(8, "0");
        const alpha = field.alpha ? text.slice(0, 2) : "ff";
        return "#" + alpha + text.slice(6, 8) + text.slice(4, 6) + text.slice(2, 4);
    }

    function fromColour(text: string): real {
        return parseInt(text.slice(1, 3) + text.slice(7, 9) + text.slice(5, 7) + text.slice(3, 5), 16);
    }

    enabled: field.enabled
    opacity: enabled ? 1 : 0.5
    visible: sourceComponent !== null
    sourceComponent: ({
            bool: toggle,
            int: number,
            float: number,
            text: line,
            password: line,
            multiline: multiline,
            info: info,
            path: path,
            list: field.editable ? line : list,
            colour: colour,
            font: font,
            strings: strings,
            button: button,
            group: group
        })[field.kind] ?? null

    HoverHandler {
        id: hover
    }

    ToolTip.visible: hover.hovered && field.help !== ""
    ToolTip.text: field.help
    ToolTip.delay: 800

    component Named: ColumnLayout {
        spacing: 3

        Caption {
            Layout.fillWidth: true
            visible: text !== ""
            text: root.field.label
            quiet: true
        }
    }

    Component {
        id: toggle

        Check {
            text: root.field.label
            checked: root.value ?? false
            onToggled: root.set(checked)
        }
    }

    Component {
        id: number

        Named {
            RowLayout {
                Layout.fillWidth: true
                spacing: 6

                Bar {
                    Layout.fillWidth: true
                    visible: root.field.max - root.field.min <= 10000
                    from: root.field.min
                    to: root.field.max
                    stepSize: root.field.step
                    value: root.value ?? 0
                    Accessible.name: root.field.label
                    onMoved: root.set(root.field.kind === "int" ? Math.round(value) : value)
                }

                NumberField {
                    Layout.preferredWidth: Theme.size(74)
                    number: root.value ?? 0
                    decimals: root.field.kind === "int" ? 0 : 2
                    minimum: root.field.min
                    maximum: root.field.max
                    Accessible.name: root.field.label
                    onEntered: number => root.set(root.field.kind === "int" ? Math.round(number) : number)
                }

                Caption {
                    visible: text !== ""
                    text: root.field.suffix.trim()
                    quiet: true
                }
            }
        }
    }

    Component {
        id: line

        Named {
            Field {
                Layout.fillWidth: true
                text: root.value ?? ""
                echoMode: root.field.kind === "password" ? TextInput.Password : TextInput.Normal
                Accessible.name: root.field.label
                onTextEdited: root.set(text)
            }
        }
    }

    Component {
        id: multiline

        Named {
            TextArea {
                id: area

                Layout.fillWidth: true
                Layout.preferredHeight: Math.max(72, implicitHeight)
                text: root.value ?? ""
                color: Theme.text
                font.pixelSize: Theme.normal
                wrapMode: TextArea.Wrap
                textFormat: TextEdit.PlainText
                Accessible.name: root.field.label
                onTextChanged: {
                    if (activeFocus && text !== (root.value ?? "")) {
                        root.set(text);
                    }
                }

                background: Rectangle {
                    radius: Theme.radius
                    color: Theme.window
                    border.color: area.activeFocus ? Theme.accent : Theme.line
                }
            }
        }
    }

    Component {
        id: info

        Caption {
            text: root.field.label
            quiet: true
            wrapMode: Text.WordWrap
        }
    }

    Component {
        id: path

        Named {
            RowLayout {
                Layout.fillWidth: true

                Field {
                    Layout.fillWidth: true
                    text: root.value ?? ""
                    Accessible.name: root.field.label
                    onEditingFinished: {
                        if (text !== (root.value ?? "")) {
                            root.set(text);
                        }
                    }
                }

                TextButton {
                    text: "Choose"
                    onClicked: Backend.pick(root.field.mode, root.field.filter, root.value ?? "", value => root.set(value))
                }
            }
        }
    }

    Component {
        id: list

        Named {
            Choice {
                Layout.fillWidth: true
                options: root.field.options
                // A setting that nobody has touched can be missing, as in OBS.
                value: root.value ?? ({
                        number: 0,
                        string: "",
                        boolean: false
                    })[typeof options[0]?.value]
                Accessible.name: root.field.label
                onChosen: value => root.set(value)
            }
        }
    }

    Component {
        id: colour

        RowLayout {
            Caption {
                Layout.fillWidth: true
                text: root.field.label
                quiet: true
            }

            Button {
                id: swatch

                implicitWidth: Theme.size(74)
                implicitHeight: Theme.controlHeight
                Accessible.name: root.field.label
                onClicked: Backend.pick("colour", "", root.toColour(root.value), value => root.set(root.fromColour(value)))

                background: Rectangle {
                    radius: Theme.radius
                    color: root.toColour(root.value)
                    border.width: swatch.visualFocus ? 2 : 1
                    border.color: swatch.visualFocus ? Theme.text : Theme.line
                }
            }
        }
    }

    Component {
        id: font

        Named {
            TextButton {
                Layout.fillWidth: true
                text: (root.value?.face ?? "Choose a font") + (root.value?.size ? ", " + root.value.size : "")
                // The OBS flags are 1 for bold and 2 for italic.
                onClicked: Backend.pick("font", "", root.value?.face ?? "", value => root.set({
                        face: value.face,
                        size: value.size,
                        style: value.style,
                        flags: (value.bold ? 1 : 0) + (value.italic ? 2 : 0)
                    }))
            }
        }
    }

    Component {
        id: strings

        Named {
            id: rows

            readonly property var entries: root.value ?? []

            Repeater {
                model: rows.entries.length

                RowLayout {
                    id: entry

                    required property int index

                    Layout.fillWidth: true

                    Caption {
                        Layout.fillWidth: true
                        text: rows.entries[entry.index]?.value ?? ""
                        elide: Text.ElideLeft
                    }

                    IconButton {
                        iconName: "remove"
                        help: "Remove"
                        onClicked: root.set(rows.entries.filter((_, index) => index !== entry.index))
                    }
                }
            }

            TextButton {
                visible: root.field.files
                text: "Add a file"
                onClicked: Backend.pick("open", "", "", value => root.set(rows.entries.concat([
                        {
                            value: value,
                            selected: false,
                            hidden: false
                        }
                    ])))
            }
        }
    }

    Component {
        id: button

        TextButton {
            text: root.field.label
            onClicked: Backend.run("pressField", {
                name: root.field.name
            })
        }
    }

    Component {
        id: group

        ColumnLayout {
            spacing: 8

            Check {
                visible: root.field.checkable
                text: root.field.label
                checked: root.value ?? false
                padding: 0
                onToggled: root.set(checked)
            }

            Caption {
                visible: !root.field.checkable
                text: root.field.label
                font.weight: Font.DemiBold
            }

            Repeater {
                model: root.field.checkable && !(root.value ?? false) ? 0 : root.field.fields.length

                // A type cannot contain itself directly.
                Loader {
                    required property int index

                    Layout.fillWidth: true
                    Layout.leftMargin: 10
                    Component.onCompleted: setSource("PropertyRow.qml", {
                        field: Qt.binding(() => root.field.fields[index] ?? Backend.noField)
                    })
                }
            }
        }
    }
}
