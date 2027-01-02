pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic

// A few choices side by side.
Rectangle {
    id: root

    required property var options
    property var value

    signal chosen(var value)

    implicitWidth: row.implicitWidth + 4
    implicitHeight: Theme.controlHeight
    radius: Theme.radius
    color: Theme.window
    border.width: 1
    border.color: Theme.edge

    Row {
        id: row

        anchors.fill: parent
        anchors.margins: 2

        Repeater {
            model: root.options

            AbstractButton {
                id: segment

                required property var modelData
                readonly property bool isCurrent: root.value === modelData.value

                width: Math.max(implicitWidth, (root.width - 4) / root.options.length)
                height: row.height
                leftPadding: 10
                rightPadding: 10
                checkable: false
                Accessible.role: Accessible.RadioButton
                Accessible.name: modelData.label
                Accessible.checked: isCurrent
                onClicked: root.chosen(modelData.value)
                Keys.onReturnPressed: clicked()

                contentItem: Caption {
                    text: segment.modelData.label
                    color: segment.isCurrent ? Theme.onStrong : Theme.text
                    horizontalAlignment: Text.AlignHCenter
                }

                background: Rectangle {
                    radius: Theme.radius - 1
                    color: segment.isCurrent ? Theme.accent : segment.hovered ? Theme.control : "transparent"
                    border.width: segment.visualFocus ? 2 : 0
                    border.color: Theme.text
                }
            }
        }
    }
}
