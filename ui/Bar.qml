import QtQuick
import QtQuick.Controls.Basic

Slider {
    id: root

    implicitHeight: Theme.size(24)

    background: Rectangle {
        x: root.leftPadding
        y: (root.height - height) / 2
        width: root.availableWidth
        height: 4
        radius: 2
        color: Theme.controlHover

        Rectangle {
            width: root.visualPosition * parent.width
            height: parent.height
            radius: 2
            color: Theme.accent
        }
    }

    handle: Rectangle {
        x: root.leftPadding + root.visualPosition * (root.availableWidth - width)
        y: (root.height - height) / 2
        width: 16
        height: 16
        radius: 8
        color: Theme.text
        border.width: root.visualFocus ? 3 : 0
        border.color: Theme.accent
    }
}
