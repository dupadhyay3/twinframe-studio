import QtQuick
import QtQuick.Layouts

// Keeps a place free for one native preview, in the shape of its layout. QML
// cannot draw over it.
Item {
    id: root

    required property int layoutIndex
    property bool covered: false
    readonly property bool isEdited: Backend.layout === (layoutIndex === 0 ? "horizontal" : "vertical")
    // In Studio Mode it can show the edited layout as it is on air.
    readonly property bool isMirror: Backend.studio?.view === "beside" && !isEdited
    readonly property bool isHorizontal: (layoutIndex === 0) !== isMirror
    readonly property string layoutName: isHorizontal ? "horizontal" : "vertical"
    readonly property real ratio: isHorizontal ? 16 / 9 : 9 / 16
    readonly property real zoom: isMirror ? 1 : Backend.zooms[layoutIndex]
    readonly property bool isShown: visible && !covered && !Backend.previewsPaused && screen.width >= 32 && screen.height >= 32

    // The first setup has a preview of its own, which a hidden one must leave alone.
    property bool wasShown: false

    function place(): void {
        if (!isShown && !wasShown) {
            return;
        }
        wasShown = isShown;
        const corner = screen.mapToItem(null, 0, 0);
        Backend.previewPlaced(layoutIndex, corner.x, corner.y, screen.width, screen.height, isShown);
    }

    onIsShownChanged: Qt.callLater(place)
    onXChanged: Qt.callLater(place)
    onYChanged: Qt.callLater(place)

    Connections {
        target: Backend

        function onStartedChanged(): void {
            root.place();
        }
    }

    // Right above the picture.
    RowLayout {
        id: caption

        readonly property string streaming: Backend.streamsOf(root.layoutName)

        x: (parent.width - width) / 2
        y: screen.y - height - 2
        width: Math.min(implicitWidth, parent.width)
        height: Theme.size(22)
        spacing: 8

        Caption {
            Layout.fillWidth: true
            text: root.isMirror ? "On air: " + Backend.studio.name : Backend.studio?.view === "beside" ? "Edited: " + (Backend.scenes.find(scene => scene.id === Backend.scene)?.name ?? "") : (root.isHorizontal ? "Horizontal" : "Vertical") + (Backend.studio?.view === "onAir" ? ", on air" : Backend.previewsLocked ? ", locked" : root.isEdited && root.width >= Theme.size(260) ? ", editing" : "") + (root.zoom > 1 ? ", " + Math.round(root.zoom * 100) + "%" : "")
            quiet: !root.isEdited && !root.isMirror
            font.pixelSize: Theme.small
        }

        Caption {
            text: ({
                    live: "Live",
                    problem: "Connecting",
                    wanted: "Goes live",
                    noChannel: "No channel yet",
                    off: "Not streamed"
                })[caption.streaming]
            color: caption.streaming === "live" ? Theme.liveText : caption.streaming === "problem" ? Theme.warning : caption.streaming === "wanted" ? Theme.text : Theme.quiet
            font.pixelSize: Theme.small
            font.weight: caption.streaming === "live" ? Font.DemiBold : Font.Normal
            visible: Backend.studio?.view !== "beside" || root.isMirror
            Accessible.name: (root.isHorizontal ? "Horizontal: " : "Vertical: ") + text
        }
    }

    Rectangle {
        anchors.fill: screen
        anchors.margins: -2
        color: "black"
        border.width: 2
        border.color: root.isMirror ? Theme.live : root.isEdited ? Theme.accent : Theme.line
        radius: 2

        Caption {
            anchors.centerIn: parent
            width: parent.width - 16
            visible: Backend.previewsPaused
            text: "Preview paused"
            quiet: true
            wrapMode: Text.WordWrap
            horizontalAlignment: Text.AlignHCenter
        }
    }

    Item {
        id: screen

        readonly property real roomWidth: root.width - 4
        readonly property real roomHeight: root.height - caption.height - 6

        width: Math.floor(Math.min(roomWidth, roomHeight * root.ratio))
        height: Math.floor(Math.min(roomHeight, roomWidth / root.ratio))
        x: Math.floor((root.width - width) / 2)
        y: caption.height + Math.floor((roomHeight - height) / 2) + 4
        onWidthChanged: Qt.callLater(root.place)
        onHeightChanged: Qt.callLater(root.place)
        onXChanged: Qt.callLater(root.place)
        onYChanged: Qt.callLater(root.place)
    }
}
