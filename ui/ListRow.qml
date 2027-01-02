import QtQuick
import QtQuick.Controls.Basic

AbstractButton {
    id: root

    property bool isCurrent: false

    // Whether it can be dragged to another place in its list.
    property bool canMove: false
    // The row that it would stand before.
    property int gap: 0
    readonly property ListView list: ListView.view

    // To before the row with this number. The number of rows means the end.
    signal dropped(int before)

    // With the right mouse button, or the menu key.
    signal menuRequested

    z: drag.active ? 1 : 0
    implicitHeight: Theme.size(34)
    Keys.onMenuPressed: menuRequested()

    TapHandler {
        acceptedButtons: Qt.RightButton
        onTapped: root.menuRequested()
    }

    DragHandler {
        id: drag

        enabled: root.canMove
        target: null
        xAxis.enabled: false
        acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad | PointerDevice.Stylus
        cursorShape: active ? Qt.ClosedHandCursor : undefined
        onCentroidChanged: {
            if (active) {
                root.gap = Math.max(0, Math.min(root.list.count, Math.round((root.y - root.list.originY + centroid.position.y) / root.height)));
                root.list.positionViewAtIndex(Math.min(root.gap, root.list.count - 1), ListView.Contain);
            }
        }
        onActiveChanged: {
            if (!active) {
                root.dropped(root.gap);
            }
        }
        onCanceled: root.gap = -1
    }

    // Where it goes.
    Rectangle {
        visible: drag.active
        y: root.gap * root.height - root.y + (root.list?.originY ?? 0) - 1
        width: root.width
        height: 3
        radius: 1
        color: Theme.accentText
    }

    background: Rectangle {
        radius: Theme.radius
        color: root.isCurrent ? Theme.controlHover : root.hovered ? Theme.control : "transparent"
        border.width: root.visualFocus ? 2 : 0
        border.color: Theme.text

        Rectangle {
            visible: root.isCurrent
            width: 3
            height: parent.height - 12
            anchors.verticalCenter: parent.verticalCenter
            radius: 2
            color: Theme.accent
        }
    }
}
