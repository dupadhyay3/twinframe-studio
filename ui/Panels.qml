pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic

// Panels beside or above each other, with a border that can be dragged (UI-08).
SplitView {
    id: root

    handle: Item {
        id: handle

        implicitWidth: Theme.gap
        implicitHeight: Theme.gap

        Rectangle {
            readonly property bool isUpright: root.orientation === Qt.Horizontal

            anchors.centerIn: parent
            width: isUpright ? 2 : Math.min(40, parent.width)
            height: isUpright ? Math.min(40, parent.height) : 2
            radius: 1
            color: handle.SplitHandle.pressed ? Theme.accent : handle.SplitHandle.hovered ? Theme.quiet : "transparent"
        }
    }
}
