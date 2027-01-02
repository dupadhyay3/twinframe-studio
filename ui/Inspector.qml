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
    // Stays when another source is selected.
    property string tab: "settings"
    readonly property bool hasTabs: item !== null && about !== null && filter === null
    // A group has only a place.
    readonly property bool showPlace: item !== null && filter === null && (!hasTabs || tab === "place")
    readonly property bool isGroup: item?.isGroup ?? false

    title: filter?.name ?? about?.name ?? item?.name ?? "Transition between scenes"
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

            Segments {
                visible: root.hasTabs
                Layout.fillWidth: true
                options: [["Settings", "settings"], ["Place", "place"]].map(([label, value]) => ({
                            label: label,
                            value: value
                        }))
                value: root.tab
                onChosen: value => root.tab = value
            }

            TextButton {
                visible: root.filter !== null
                text: "Back to " + (root.about?.name ?? "")
                onClicked: Backend.run("openForm", {
                    source: root.about.source
                })
            }

            Flow {
                visible: !root.showPlace && root.filter === null && (root.about?.hasPicture ?? false)
                Layout.fillWidth: true
                spacing: 6

                TextButton {
                    visible: root.about?.canInteract ?? false
                    text: "Click in the page"
                    help: "Opens a window where you can click and type, for example to sign in"
                    onClicked: Backend.run("interact", {
                        source: root.about.source
                    })
                }

                TextButton {
                    text: "Save a screenshot"
                    help: "Saves a picture of this source"
                    onClicked: Backend.run("takeScreenshot", {
                        name: root.about.name
                    })
                }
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
                            Layout.preferredWidth: Theme.size(50)
                            text: place.modelData[0]
                            quiet: true
                        }

                        NumberField {
                            Layout.fillWidth: true
                            Layout.preferredWidth: Theme.size(60)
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
                    Layout.fillWidth: true
                    text: "Crop (left, top, right, bottom)"
                    quiet: true
                    wrapMode: Text.WordWrap
                }

                Repeater {
                    model: ["left", "top", "right", "bottom"]

                    NumberField {
                        required property string modelData

                        visible: !root.isGroup
                        Layout.fillWidth: true
                        Layout.preferredWidth: Theme.size(50)
                        number: root.item?.crop?.[modelData] ?? 0
                        minimum: 0
                        Accessible.name: "Crop " + modelData
                        onEntered: number => root.setCrop(modelData, number)
                    }
                }

                RowLayout {
                    visible: !root.isGroup
                    Layout.columnSpan: 2
                    Layout.fillWidth: true

                    Caption {
                        Layout.preferredWidth: Theme.size(50)
                        text: "Rotate"
                        quiet: true
                    }

                    NumberField {
                        Layout.fillWidth: true
                        Layout.preferredWidth: Theme.size(60)
                        number: root.item?.rotation ?? 0
                        unit: "°"
                        Accessible.name: "Rotate in degrees"
                        onEntered: number => Backend.run("setRotation", {
                                item: root.item.id,
                                degrees: number
                            })
                    }
                }

                RowLayout {
                    Layout.columnSpan: root.isGroup ? 4 : 2
                    spacing: 6

                    TextButton {
                        Layout.fillWidth: true
                        text: "Fill"
                        help: "Cover all, cut the rest"
                        onClicked: Backend.run("fill", {
                            item: root.item.id
                        })
                    }

                    TextButton {
                        Layout.fillWidth: true
                        text: "Fit"
                        help: "Whole, as large as it fits"
                        onClicked: Backend.run("fit", {
                            item: root.item.id
                        })
                    }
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
                    colour: root.item?.flip?.across ? Theme.accentText : Theme.text
                    onClicked: root.flip("across")
                }

                IconButton {
                    visible: !root.isGroup
                    iconName: "flipDown"
                    help: "Flip top and bottom"
                    colour: root.item?.flip?.down ? Theme.accentText : Theme.text
                    onClicked: root.flip("down")
                }

                IconButton {
                    visible: !root.isGroup
                    iconName: "copy"
                    help: "Copy this place, size, crop and rotation"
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
                    Layout.preferredWidth: Theme.size(50)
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

            // What viewers see when the source is shown or hidden (SRC-12).
            Repeater {
                model: root.showPlace && !root.isGroup ? [["Show", "appear"], ["Hide", "vanish"]] : []

                RowLayout {
                    id: change

                    required property var modelData
                    readonly property var current: root.item?.[modelData[1]] ?? null

                    function send(kind: var, duration: int): void {
                        Backend.run("setItemTransition", {
                            item: root.item.id,
                            show: modelData[1] === "appear",
                            kind: kind,
                            durationMs: duration
                        });
                    }

                    Layout.fillWidth: true

                    Caption {
                        Layout.preferredWidth: Theme.size(50)
                        text: change.modelData[0]
                        quiet: true
                    }

                    Choice {
                        Layout.fillWidth: true
                        options: [
                            {
                                label: "At once",
                                value: null
                            },
                            ...Backend.itemTransitions]
                        value: change.current?.kind ?? null
                        Accessible.name: change.modelData[0]
                        onChosen: value => change.send(value, change.current?.durationMs ?? 300)
                    }

                    NumberField {
                        Layout.preferredWidth: Theme.size(74)
                        visible: change.current !== null
                        number: change.current?.durationMs ?? 300
                        unit: "ms"
                        minimum: 50
                        maximum: 20000
                        Accessible.name: change.modelData[0] + " time in milliseconds"
                        onEntered: number => change.send(change.current.kind, Math.round(number))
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

            Repeater {
                model: root.showPlace ? 0 : Backend.form?.fields.length ?? 0

                PropertyRow {
                    required property int index

                    Layout.fillWidth: true
                    field: Backend.form?.fields[index] ?? Backend.noField
                }
            }

            FiltersPanel {
                visible: root.about !== null && root.filter === null && !root.showPlace
                Layout.fillWidth: true
            }
        }
    }
}
