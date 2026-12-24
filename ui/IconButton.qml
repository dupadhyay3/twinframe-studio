import QtQuick
import QtQuick.Controls.Basic

// An icon needs `help`, which is its tooltip and its name for screen readers.
AbstractButton {
    id: root

    required property string iconName
    required property string help
    property color colour: Theme.text

    implicitWidth: Theme.size(28)
    implicitHeight: Theme.size(28)
    opacity: enabled ? 1 : 0.35
    Accessible.name: help
    ToolTip.visible: hovered
    ToolTip.text: help
    ToolTip.delay: 600
    Keys.onReturnPressed: clicked()
    Keys.onEnterPressed: clicked()

    contentItem: Item {
        Icon {
            anchors.centerIn: parent
            name: root.iconName
            color: root.colour
        }
    }

    background: Rectangle {
        radius: Theme.radius
        color: root.hovered || root.down ? Theme.controlHover : "transparent"
        border.width: root.visualFocus ? 2 : 0
        border.color: Theme.text
    }
}
