import QtQuick
import QtQuick.Controls.Basic

CheckBox {
    id: root

    implicitHeight: Math.max(Theme.size(28), implicitContentHeight)
    padding: 0
    spacing: 8

    indicator: Rectangle {
        y: (root.height - height) / 2
        width: 20
        height: 20
        radius: 4
        color: root.checked ? Theme.accent : Theme.window
        border.width: root.visualFocus ? 2 : 1
        border.color: root.visualFocus ? Theme.text : Theme.line

        Icon {
            anchors.centerIn: parent
            width: 14
            height: 14
            visible: root.checked
            name: "check"
            color: Theme.onStrong
        }
    }

    contentItem: Caption {
        leftPadding: 28
        text: root.text
        wrapMode: Text.WordWrap
    }
}
