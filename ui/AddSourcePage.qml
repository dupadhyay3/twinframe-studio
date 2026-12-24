pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

// Adds a source to the edited layout, or a sound to every scene.
Sheet {
    id: root

    property bool forEveryScene: false
    property bool alsoOther: false
    readonly property var groups: forEveryScene ? [["Sound", "audio"]] : [["Screen and camera", "capture"], ["Pictures, video and text", "media"], ["Sound, for this scene only. Both layouts play it. For every scene, use + next to Audio.", "audio"], ["More, and from plugins", "other"]]

    title: forEveryScene ? "Add a sound to every scene" : "Add to the " + Backend.layout + " layout"

    ScrollView {
        id: scroll

        anchors.fill: parent
        contentWidth: availableWidth

        ColumnLayout {
            width: scroll.availableWidth
            spacing: 12

            Check {
                visible: !root.forEveryScene
                text: "Also add it to the " + (Backend.layout === "horizontal" ? "vertical" : "horizontal") + " layout"
                checked: root.alsoOther
                onToggled: root.alsoOther = checked
            }

            Repeater {
                model: root.groups

                ColumnLayout {
                    id: group

                    required property var modelData
                    readonly property var choices: Backend.choices.filter(choice => choice.category === modelData[1])

                    visible: choices.length > 0
                    spacing: 8

                    Caption {
                        Layout.fillWidth: true
                        text: group.modelData[0]
                        quiet: true
                        wrapMode: Text.WordWrap
                    }

                    Flow {
                        Layout.fillWidth: true
                        spacing: 8

                        Repeater {
                            model: group.choices

                            TextButton {
                                required property var modelData

                                width: Math.max(170, implicitWidth)
                                height: 48
                                text: modelData.label
                                onClicked: {
                                    const choice = {
                                        kind: modelData.kind,
                                        label: modelData.label
                                    };
                                    if (root.forEveryScene) {
                                        Backend.run("addGlobalAudio", choice);
                                    } else {
                                        choice.link = root.alsoOther;
                                        Backend.run("addSource", choice);
                                    }
                                    root.closed();
                                }
                            }
                        }
                    }
                }
            }

            ColumnLayout {
                visible: !root.forEveryScene && Backend.showableScenes.length > 0
                spacing: 8

                Caption {
                    text: "Another scene, inside this one"
                    quiet: true
                }

                Flow {
                    Layout.fillWidth: true
                    spacing: 8

                    Repeater {
                        model: Backend.showableScenes

                        TextButton {
                            required property var modelData

                            text: modelData.name
                            onClicked: {
                                Backend.run("showScene", {
                                    scene: modelData.id,
                                    link: root.alsoOther
                                });
                                root.closed();
                            }
                        }
                    }
                }
            }

            ColumnLayout {
                visible: !root.forEveryScene && Backend.existing.length > 0
                spacing: 8

                Caption {
                    text: "Already in this collection"
                    quiet: true
                }

                Flow {
                    Layout.fillWidth: true
                    spacing: 8

                    Repeater {
                        model: Backend.existing

                        TextButton {
                            required property var modelData

                            text: modelData.name
                            iconName: "linked"
                            onClicked: {
                                Backend.run("addExisting", {
                                    source: modelData.source,
                                    link: root.alsoOther
                                });
                                root.closed();
                            }
                        }
                    }
                }
            }
        }
    }
}
