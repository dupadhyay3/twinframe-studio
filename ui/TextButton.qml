import QtQuick
import QtQuick.Controls.Basic

Button {
    id: root

    property color colour: Theme.control
    readonly property color ink: Qt.colorEqual(colour, Theme.accent) || Qt.colorEqual(colour, Theme.live) ? Theme.onStrong : Theme.text
    property string iconName
    property string help

    implicitHeight: Theme.controlHeight
    leftPadding: 12
    rightPadding: 12
    opacity: enabled ? 1 : 0.45
    Accessible.name: text || help
    ToolTip.visible: hovered && help !== ""
    ToolTip.text: help
    ToolTip.delay: 600
    Keys.onReturnPressed: clicked()
    Keys.onEnterPressed: clicked()

    contentItem: Item {
        implicitWidth: row.implicitWidth
        implicitHeight: row.implicitHeight

        Row {
            id: row

            anchors.centerIn: parent
            spacing: 6

            Icon {
                anchors.verticalCenter: parent.verticalCenter
                visible: root.iconName !== ""
                name: root.iconName
                color: root.ink
            }

            Caption {
                anchors.verticalCenter: parent.verticalCenter
                visible: root.text !== ""
                text: root.text
                color: root.ink
                font.weight: Font.Medium
            }
        }
    }

    background: Rectangle {
        radius: Theme.radius
        color: root.down ? Qt.darker(root.colour, 1.2) : root.hovered ? Qt.lighter(root.colour, 1.2) : root.colour
        border.width: root.visualFocus ? 2 : 0
        border.color: Theme.text
    }
}
