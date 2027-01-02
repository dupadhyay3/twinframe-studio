import QtQuick
import QtQuick.Layouts

// Both previews side by side when there is room, otherwise one at a time (UI-06,
// UI-12).
Item {
    id: root

    property bool covered: false
    property string show: "both"
    readonly property bool isWide: width >= Theme.size(520)
    readonly property bool isTight: width < Theme.size(620)
    // Studio Mode with what is edited beside what is on air (VID-04). A narrow
    // window shows only what is edited.
    readonly property bool isStudio: Backend.studio?.view === "beside"
    readonly property bool sideBySide: isWide && (show === "both" || isStudio)
    readonly property real half: (width - 12) / 2
    readonly property real slotTop: tabs.height + 4 + (sceneChoice.visible ? sceneChoice.height + 6 : 0) + (studio.visible ? studio.height + 6 : 0)
    // Shares the width so that both previews get the same height.
    readonly property real horizontalShare: (16 / 9) / (16 / 9 + 9 / 16)

    RowLayout {
        id: tabs

        width: root.width
        spacing: 8

        TextButton {
            visible: root.isWide
            text: Backend.studio ? (root.isTight ? "End Studio" : "End Studio Mode") : "Studio Mode"
            help: Backend.studio ? "Changes go on air at once again" : "Edit a scene while viewers keep seeing the one on air"
            onClicked: Backend.run("setStudio", {
                on: !Backend.studio
            })
        }

        Item {
            Layout.fillWidth: true
        }

        Segments {
            Layout.fillWidth: true
            Layout.minimumWidth: implicitWidth
            Layout.maximumWidth: Theme.size(300)
            options: (root.isWide && !root.isStudio ? [
                    {
                        label: "Both",
                        value: "both"
                    }
                ] : []).concat([
                {
                    label: "Horizontal",
                    value: "horizontal"
                },
                {
                    label: "Vertical",
                    value: "vertical"
                }
            ])
            value: root.sideBySide && !root.isStudio ? "both" : Backend.layout
            onChosen: value => {
                if (!root.isStudio) {
                    root.show = value;
                }
                if (value !== "both") {
                    Backend.run("editLayout", {
                        layout: value
                    });
                }
            }
        }

        Item {
            Layout.fillWidth: true
        }

        TextButton {
            visible: root.isWide
            text: (Backend.previewsPaused ? "Show" : "Pause") + (root.isTight ? "" : " previews")
            Accessible.name: text + (root.isTight ? " previews" : "")
            help: "Pausing saves some work on a weak computer. It does not change your stream."
            onClicked: Backend.run("pausePreviews", {
                on: !Backend.previewsPaused
            })
        }
    }

    // Takes the place of the scene list in the compact view (UI-15).
    Choice {
        id: sceneChoice

        y: tabs.height + 6
        width: root.width
        height: visible ? implicitHeight : 0
        visible: Backend.compact
        options: Backend.scenes.map(scene => ({
                    label: scene.name,
                    value: scene.id
                }))
        value: Backend.scene
        Accessible.name: "Scene"
        onChosen: value => Backend.run("selectScene", {
                scene: value
            })
    }

    // Studio Mode (VID-04, EDT-09).
    RowLayout {
        id: studio

        x: 0
        y: tabs.height + 6 + (sceneChoice.visible ? sceneChoice.height + 6 : 0)
        width: root.width
        height: visible ? implicitHeight : 0
        visible: Backend.studio !== null
        spacing: 8

        Segments {
            options: [[root.isWide ? "Side by side" : "Edited", "beside"], ...(root.isWide ? [["Edited", "edited"]] : []), ["On air", "onAir"]].map(([label, value]) => ({
                        label: label,
                        value: value
                    }))
            value: root.isWide || Backend.studio?.view !== "edited" ? Backend.studio?.view : "beside"
            onChosen: value => Backend.run("viewStudio", {
                    view: value
                })
        }

        Caption {
            Layout.fillWidth: true
            text: Backend.studio?.changed ? "Viewers still see " + Backend.studio.name : "Viewers see the same"
            quiet: true
            elide: Text.ElideRight
        }

        TextButton {
            text: "Put on air"
            help: "Shows viewers the edited scene, in both layouts"
            colour: Theme.accent
            enabled: Backend.studio?.changed ?? false
            onClicked: Backend.run("putOnAir")
        }
    }

    PreviewSlot {
        layoutIndex: 0
        covered: root.covered
        visible: root.sideBySide || Backend.layout === "horizontal"
        // What is edited is on the left.
        x: root.isStudio && root.sideBySide && !isEdited ? root.width - width : 0
        y: root.slotTop
        width: root.isStudio && root.sideBySide ? root.half : root.sideBySide ? Math.max(root.width * root.horizontalShare, root.width - height * 9 / 16 - 12) - 10 : root.width
        height: root.height - y
    }

    PreviewSlot {
        id: vertical

        layoutIndex: 1
        covered: root.covered
        visible: root.sideBySide || Backend.layout === "vertical"
        x: root.isStudio && isEdited ? 0 : root.width - width
        y: root.slotTop
        width: root.isStudio && root.sideBySide ? root.half : root.sideBySide ? Math.min(root.width * (1 - root.horizontalShare), height * 9 / 16 + 12) : root.width
        height: root.height - y
    }
}
