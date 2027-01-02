pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

// The sources of the layout that is being edited (ORI-04, EDT-11).
Section {
    id: root

    signal addRequested
    signal createVerticalRequested

    // Groups whose sources are not listed.
    property var closed: ({})
    readonly property var rows: Backend.items.filter(item => !closed[item.group])

    function toggle(group: int): void {
        const next = Object.assign({}, closed);
        next[group] = !next[group];
        closed = next;
    }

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
                help: "Stacks the horizontal sources and fills the frame"
                onClicked: Backend.run("createVertical", {
                    replace: false
                })
            }
        }

        ListView {
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            model: root.rows.length
            boundsBehavior: Flickable.StopAtBounds
            // Rows are dragged. The wheel scrolls.
            acceptedButtons: Qt.NoButton
            cacheBuffer: 4000
            ScrollBar.vertical: ScrollBar {}

            delegate: ListRow {
                id: row

                required property int index
                readonly property var item: root.rows[index] ?? {
                    id: 0,
                    source: 0,
                    name: "",
                    visible: true,
                    shown: true,
                    locked: false,
                    linked: false,
                    available: true
                }
                readonly property bool showsAll: isCurrent || hovered
                readonly property bool isGroup: item.isGroup ?? false
                readonly property bool isClosed: root.closed[item.id] ?? false

                width: ListView.view.width
                isCurrent: Backend.selected?.id === item.id
                Accessible.name: isGroup ? "Group " + item.name : item.name
                onClicked: Backend.run("selectItem", {
                    item: item.id
                })
                onDoubleClicked: name.edit()
                canMove: !name.editing
                // The first row is in front of all others.
                onDropped: before => {
                    const isUp = before <= index;
                    const other = root.rows[isUp ? before : before - 1];
                    if (before >= 0 && other && other.id !== item.id) {
                        Backend.run("placeBeside", {
                            item: item.id,
                            other: other.id,
                            inFront: isUp
                        });
                    }
                }
                onMenuRequested: {
                    clicked();
                    Backend.openMenu(Menus.item(() => name.edit()));
                }
                Keys.onPressed: event => {
                    if (event.key === Qt.Key_F2) {
                        name.edit();
                    } else if (row.isGroup && event.key === (row.isClosed ? Qt.Key_Right : Qt.Key_Left)) {
                        root.toggle(row.item.id);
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
                    anchors.leftMargin: row.item.group ? 24 : 6
                    spacing: 0

                    IconButton {
                        visible: row.isGroup
                        iconName: row.isClosed ? "right" : "down"
                        help: row.isClosed ? "Show its sources" : "Hide its sources from the list"
                        onClicked: root.toggle(row.item.id)
                    }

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
                        name: row.item.name
                        note: !row.item.available ? "missing plugin" : row.item.lacksFile ? "missing file" : ""
                        opacity: row.item.shown && row.item.available ? 1 : 0.55
                        onRenamed: text => {
                            if (row.isGroup) {
                                Backend.run("renameGroup", {
                                    group: row.item.id,
                                    name: text
                                });
                            } else {
                                Backend.run("renameSource", {
                                    source: row.item.source,
                                    name: text
                                });
                            }
                        }
                    }

                    IconButton {
                        visible: row.item.linked
                        iconName: "linked"
                        help: "Shared with the other layout. Click to make this a separate copy."
                        colour: Theme.accentText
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
            text: width < Theme.size(205) ? "Start again" : "Start again from horizontal"
            help: "Makes this layout again from the horizontal one"
            onClicked: root.createVerticalRequested()
        }
    }
}
