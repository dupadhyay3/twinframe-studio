import QtQuick
import QtQuick.Controls.Basic

TextField {
    id: root

    implicitHeight: Theme.controlHeight
    color: Theme.text
    placeholderTextColor: Theme.quiet
    font.pixelSize: Theme.normal
    selectByMouse: true

    background: Rectangle {
        radius: Theme.radius
        color: Theme.window
        border.width: root.activeFocus ? 2 : 1
        border.color: root.activeFocus ? Theme.accent : Theme.line
    }
}
