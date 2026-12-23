import QtQuick

// Both previews side by side when there is room, otherwise one at a time (UI-06,
// UI-12).
Item {
    id: root

    property bool covered: false
    property string show: "both"
    readonly property bool isWide: width >= 520
    readonly property bool sideBySide: isWide && show === "both"
    // Shares the width so that both previews get the same height.
    readonly property real horizontalShare: (16 / 9) / (16 / 9 + 9 / 16)

    Segments {
        id: tabs

        anchors.horizontalCenter: parent.horizontalCenter
        width: 300
        options: (root.isWide ? [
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
        value: root.sideBySide ? "both" : Backend.layout
        onChosen: value => {
            root.show = value;
            if (value !== "both") {
                Backend.run("editLayout", {
                    layout: value
                });
            }
        }
    }

    TextButton {
        anchors.right: parent.right
        visible: root.isWide
        text: Backend.previewsPaused ? "Show previews" : "Pause previews"
        help: "Pausing saves some work on a weak computer. It does not change your stream."
        onClicked: Backend.run("pausePreviews", {
            on: !Backend.previewsPaused
        })
    }

    PreviewSlot {
        layoutIndex: 0
        covered: root.covered
        visible: root.sideBySide || Backend.layout === "horizontal"
        x: 0
        y: tabs.height + 4
        width: root.sideBySide ? Math.max(root.width * root.horizontalShare, root.width - height * 9 / 16 - 12) : root.width
        height: root.height - y
    }

    PreviewSlot {
        id: vertical

        layoutIndex: 1
        covered: root.covered
        visible: root.sideBySide || Backend.layout === "vertical"
        x: root.width - width
        y: tabs.height + 4
        width: root.sideBySide ? Math.min(root.width * (1 - root.horizontalShare), height * 9 / 16 + 12) : root.width
        height: root.height - y
    }
}
