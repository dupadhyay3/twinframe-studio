pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

// The place and settings of the selected source.
Section {
    id: root

    readonly property var item: Backend.selected
    readonly property var about: Backend.about
    readonly property var filter: about?.filters.find(entry => entry.id === Backend.form?.filter) ?? null
    readonly property bool showPlace: item !== null && filter === null
    readonly property bool isGroup: item?.isGroup ?? false

    title: filter?.name ?? about?.name ?? item?.name ?? "Change between scenes"
    actions: IconButton {
        iconName: "close"
        help: "Close"
        onClicked: {
            Backend.run("selectItem", {
                item: null
            });
        }
    }

    function setRect(side: string, value: real): void {
        const rect = Object.assign({}, item.rect);
        rect[side] = value;
        Backend.run("setRect", {
            item: item.id,
            rect: rect
        });
    }

    function setCrop(side: string, value: real): void {
        const crop = Object.assign({}, item.crop);
        crop[side] = Math.round(value);
        Backend.run("setCrop", {
            item: item.id,
            crop: crop
        });
    }

    function flip(side: string): void {
        const flip = Object.assign({}, item.flip);
        flip[side] = !flip[side];
        Backend.run("setFlip", {
            item: item.id,
            flip: flip
        });
    }

    ScrollView {
        id: scroll

        anchors.fill: parent
        contentWidth: availableWidth
        clip: true

        ColumnLayout {
            width: scroll.availableWidth - 10
            spacing: 10

            TextButton {
                visible: root.filter !== null
                text: "Back to " + (root.about?.name ?? "")
                onClicked: Backend.run("openForm", {
                    source: root.about.source
                })
            }

            GridLayout {
                visible: root.showPlace
                enabled: !(root.item?.locked ?? true)
                opacity: enabled ? 1 : 0.5
                Layout.fillWidth: true
                columns: 4
                columnSpacing: 6
                rowSpacing: 6

                Repeater {
                    model: [["Left", "x"], ["Top", "y"], ["Width", "width"], ["Height", "height"]]

                    RowLayout {
                        id: place

                        required property var modelData

                        Layout.columnSpan: 2
                        Layout.fillWidth: true

                        Caption {
                            Layout.preferredWidth: 44
                            text: place.modelData[0]
                            quiet: true
                        }

                        NumberField {
                            Layout.fillWidth: true
                            Layout.preferredWidth: 60
                            number: root.item?.rect[place.modelData[1]] ?? 0
                            minimum: place.modelData[1].length > 1 ? 16 : -100000
                            Accessible.name: place.modelData[0]
                            onEntered: number => root.setRect(place.modelData[1], number)
                        }
                    }
                }

                Caption {
                    visible: !root.isGroup
                    Layout.columnSpan: 4
                    text: "Cut off (left, top, right, bottom)"
                    quiet: true
                }

                Repeater {
                    model: ["left", "top", "right", "bottom"]

                    NumberField {
                        required property string modelData

                        visible: !root.isGroup
                        Layout.fillWidth: true
                        Layout.preferredWidth: 50
                        number: root.item?.crop?.[modelData] ?? 0
                        minimum: 0
                        Accessible.name: "Cut off " + modelData
                        onEntered: number => root.setCrop(modelData, number)
                    }
                }

                RowLayout {
                    visible: !root.isGroup
                    Layout.columnSpan: 2
                    Layout.fillWidth: true

                    Caption {
                        Layout.preferredWidth: 44
                        text: "Turn"
                        quiet: true
                    }

                    NumberField {
                        Layout.fillWidth: true
                        Layout.preferredWidth: 60
                        number: root.item?.rotation ?? 0
                        Accessible.name: "Turn in degrees"
                        onEntered: number => Backend.run("setRotation", {
                                item: root.item.id,
                                degrees: number
                            })
                    }
                }

                TextButton {
                    Layout.columnSpan: 2
                    Layout.fillWidth: true
                    text: "Fill"
                    iconName: "fill"
                    help: "Use the whole picture area"
                    onClicked: Backend.run("fill", {
                        item: root.item.id
                    })
                }
            }

            RowLayout {
                visible: root.showPlace
                enabled: !(root.item?.locked ?? true)
                opacity: enabled ? 1 : 0.5
                spacing: 4

                IconButton {
                    iconName: "centre"
                    help: "Move to the middle"
                    onClicked: Backend.run("centre", {
                        item: root.item.id
                    })
                }

                IconButton {
                    visible: !root.isGroup
                    iconName: "flipAcross"
                    help: "Flip left and right"
                    colour: root.item?.flip?.across ? Theme.accent : Theme.text
                    onClicked: root.flip("across")
                }

                IconButton {
                    visible: !root.isGroup
                    iconName: "flipDown"
                    help: "Flip top and bottom"
                    colour: root.item?.flip?.down ? Theme.accent : Theme.text
                    onClicked: root.flip("down")
                }

                IconButton {
                    visible: !root.isGroup
                    iconName: "copy"
                    help: "Copy this place, size, crop and turn"
                    onClicked: Backend.run("copyPlace", {
                        item: root.item.id
                    })
                }

                IconButton {
                    visible: !root.isGroup
                    enabled: Backend.placeCopied
                    iconName: "paste"
                    help: "Use the copied place"
                    onClicked: Backend.run("pastePlace", {
                        item: root.item.id
                    })
                }
            }

            RowLayout {
                visible: root.showPlace && !root.isGroup
                Layout.fillWidth: true

                Caption {
                    Layout.preferredWidth: 44
                    text: "Group"
                    quiet: true
                }

                Choice {
                    readonly property int create: -1

                    Layout.fillWidth: true
                    options: [
                        {
                            label: "Not in a group",
                            value: null
                        },
                        ...Backend.groups.map(group => ({
                                    label: group.name,
                                    value: group.id
                                })),
                        {
                            label: "New group",
                            value: create
                        }
                    ]
                    value: root.item?.group ?? null
                    Accessible.name: "Group"
                    onChosen: value => {
                        if (value === create) {
                            Backend.run("addGroup", {
                                item: root.item.id
                            });
                        } else {
                            Backend.run("setGroup", {
                                item: root.item.id,
                                group: value
                            });
                        }
                    }
                }
            }

            Caption {
                visible: root.showPlace && root.isGroup
                Layout.fillWidth: true
                text: "Select another source and choose this group to add it."
                quiet: true
                wrapMode: Text.WordWrap
            }

            TextButton {
                visible: root.showPlace && root.isGroup
                Layout.fillWidth: true
                text: "Separate the group"
                help: "Keeps its sources where they are"
                onClicked: Backend.run("ungroup", {
                    group: root.item.id
                })
            }

            Rectangle {
                visible: root.showPlace && Backend.form !== null
                Layout.fillWidth: true
                Layout.preferredHeight: 1
                color: Theme.line
            }

            Repeater {
                model: Backend.form?.fields.length ?? 0

                PropertyRow {
                    required property int index

                    Layout.fillWidth: true
                    field: Backend.form?.fields[index] ?? Backend.noField
                }
            }

            FiltersPanel {
                visible: root.about !== null && root.filter === null
                Layout.fillWidth: true
            }
        }
    }
}
