pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

// The sources of the layout that is being edited (ORI-04, EDT-11).
Section {
    id: root

    signal addRequested
    signal createVerticalRequested

    title: "Sources"
    actions: IconButton {
        iconName: "add"
        help: "Add a source"
        onClicked: root.addRequested()
    }

    ColumnLayout {
        anchors.fill: parent
        spacing: 6

        Segments {
            Layout.fillWidth: true
            options: [
                {
                    label: "Horizontal",
                    value: "horizontal"
                },
                {
                    label: "Vertical",
                    value: "vertical"
                }
            ]
            value: Backend.layout
            onChosen: value => Backend.run("editLayout", {
                    layout: value
                })
        }

        ColumnLayout {
            visible: Backend.items.length === 0
            Layout.fillWidth: true
            Layout.margins: 8
            spacing: 8

            Caption {
                Layout.fillWidth: true
                text: "This layout is empty. Add your screen, camera or a picture."
                quiet: true
                wrapMode: Text.WordWrap
            }

            TextButton {
                Layout.fillWidth: true
                text: "Add a source"
                iconName: "add"
                onClicked: root.addRequested()
            }

            TextButton {
                Layout.fillWidth: true
                visible: Backend.layout === "vertical" && !Backend.horizontalEmpty
                text: "Copy from horizontal"
                help: "Stacks the horizontal sources from top to bottom"
                onClicked: Backend.run("createVertical", {
                    replace: false
                })
            }
        }

        ListView {
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            model: Backend.items.length
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar {}

            delegate: ListRow {
                id: row

                required property int index
                readonly property var item: Backend.items[index] ?? {
                    id: 0,
                    source: 0,
                    name: "",
                    visible: true,
                    locked: false,
                    linked: false,
                    available: true
                }
                readonly property bool showsAll: isCurrent || hovered

                width: ListView.view.width
                isCurrent: Backend.selected?.id === item.id
                Accessible.name: item.name
                onClicked: Backend.run("selectItem", {
                    item: item.id
                })
                onDoubleClicked: name.edit()
                Keys.onPressed: event => {
                    if (event.key === Qt.Key_F2) {
                        name.edit();
                    } else if (event.key === Qt.Key_Delete) {
                        Backend.run("removeItem", {
                            item: item.id
                        });
                    } else {
                        return;
                    }
                    event.accepted = true;
                }

                RowLayout {
                    anchors.fill: parent
                    anchors.leftMargin: 6
                    spacing: 0

                    IconButton {
                        iconName: row.item.visible ? "visible" : "hidden"
                        help: row.item.visible ? "Hide" : "Show"
                        colour: row.item.visible ? Theme.text : Theme.quiet
                        onClicked: Backend.run("setVisible", {
                            item: row.item.id,
                            on: !row.item.visible
                        })
                    }

                    Rename {
                        id: name

                        Layout.fillWidth: true
                        Layout.leftMargin: 4
                        name: row.item.name + (row.item.available ? "" : " (missing plugin)")
                        opacity: row.item.visible && row.item.available ? 1 : 0.55
                        onRenamed: text => Backend.run("renameSource", {
                                source: row.item.source,
                                name: text
                            })
                    }

                    IconButton {
                        visible: row.item.linked
                        iconName: "linked"
                        help: "Shared with the other layout. Click to make this a separate copy."
                        colour: Theme.accent
                        onClicked: Backend.run("unlink", {
                            item: row.item.id
                        })
                    }

                    IconButton {
                        visible: row.item.locked || row.showsAll
                        iconName: row.item.locked ? "locked" : "unlocked"
                        help: row.item.locked ? "Unlock" : "Lock its place"
                        onClicked: Backend.run("setLocked", {
                            item: row.item.id,
                            on: !row.item.locked
                        })
                    }
                }
            }
        }

        RowLayout {
            visible: Backend.selected !== null
            spacing: 2

            IconButton {
                iconName: "up"
                help: "Move forward"
                onClicked: Backend.run("reorder", {
                    item: Backend.selected.id,
                    to: "forward"
                })
            }

            IconButton {
                iconName: "down"
                help: "Move backward"
                onClicked: Backend.run("reorder", {
                    item: Backend.selected.id,
                    to: "backward"
                })
            }

            IconButton {
                visible: !(Backend.selected?.linked ?? true)
                iconName: "linked"
                help: "Also show it in the other layout"
                onClicked: Backend.run("link", {
                    item: Backend.selected.id
                })
            }

            Item {
                Layout.fillWidth: true
            }

            IconButton {
                iconName: "remove"
                help: "Remove from this layout"
                onClicked: Backend.run("removeSelected")
            }
        }

        TextButton {
            Layout.fillWidth: true
            visible: Backend.layout === "vertical" && !Backend.verticalEmpty && !Backend.horizontalEmpty
            text: "Start again from horizontal"
            onClicked: root.createVerticalRequested()
        }
    }
}
