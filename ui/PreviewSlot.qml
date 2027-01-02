import QtQuick

// Keeps a place free for one native preview, in the shape of its layout. QML
// cannot draw over it.
Item {
    id: root

    required property int layoutIndex
    property bool covered: false
    readonly property string layoutName: layoutIndex === 0 ? "horizontal" : "vertical"
    readonly property real ratio: layoutIndex === 0 ? 16 / 9 : 9 / 16
    readonly property real zoom: Backend.zooms[layoutIndex]
    readonly property bool isEdited: Backend.layout === layoutName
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

    Caption {
        id: caption

        width: parent.width
        height: 24
        text: (root.layoutIndex === 0 ? "Horizontal 16:9" : "Vertical 9:16") + (Backend.studio?.viewed ? ", on air" : Backend.previewsLocked ? ", locked" : root.isEdited ? ", editing" : "") + (root.zoom > 1 ? ", " + Math.round(root.zoom * 100) + "%" : "")
        quiet: !root.isEdited
        font.pixelSize: Theme.small
        horizontalAlignment: Text.AlignHCenter
    }

    Rectangle {
        anchors.fill: screen
        anchors.margins: -2
        color: "black"
        border.width: 2
        border.color: root.isEdited ? Theme.accent : Theme.line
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
        readonly property real roomHeight: root.height - caption.height - 4

        width: Math.floor(Math.min(roomWidth, roomHeight * root.ratio))
        height: Math.floor(Math.min(roomHeight, roomWidth / root.ratio))
        x: Math.floor((root.width - width) / 2)
        y: caption.height + Math.floor((roomHeight - height) / 2) + 2
        onWidthChanged: Qt.callLater(root.place)
        onHeightChanged: Qt.callLater(root.place)
        onXChanged: Qt.callLater(root.place)
        onYChanged: Qt.callLater(root.place)
    }
}
