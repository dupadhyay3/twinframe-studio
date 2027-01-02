import QtQuick
import QtQuick.Controls.Basic

Button {
    id: root

    property color colour: Theme.control
    readonly property color ink: Qt.colorEqual(colour, Theme.accent) || Qt.colorEqual(colour, Theme.live) ? Theme.onStrong : Theme.text
    property string iconName
    property color iconColour: ink
    property string help
    // While Enter means something else than a click.
    property bool takesKeys: false

    implicitHeight: Theme.controlHeight
    leftPadding: 12
    rightPadding: 12
    opacity: enabled ? 1 : 0.45
    Accessible.name: text || help
    ToolTip.visible: hovered && help !== ""
    ToolTip.text: help
    ToolTip.delay: 600
    function press(event: var): void {
        event.accepted = !takesKeys;
        if (!takesKeys) {
            clicked();
        }
    }

    Keys.onReturnPressed: event => press(event)
    Keys.onEnterPressed: event => press(event)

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
                color: root.iconColour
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
        color: root.down ? Qt.darker(root.colour, 1.2) : !root.hovered ? root.colour : Qt.colorEqual(root.colour, Theme.control) ? Theme.controlHover : Qt.darker(root.colour, 1.1)
        border.width: root.visualFocus ? 2 : 0
        border.color: Theme.text
    }
}
