import QtQuick
import QtQuick.Controls.Basic

AbstractButton {
    id: root

    property bool isCurrent: false

    implicitHeight: Theme.size(34)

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
