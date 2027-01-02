pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic

// The services that a channel can be at.
Flow {
    id: root

    readonly property var services: [["YouTube", "youtube"], ["Twitch", "twitch"], ["Kick", "kick"], ["Restream", "restream"], ["Facebook", "facebook"], ["Instagram", "instagram"], ["Other server", "custom"]].map(([label, value]) => ({
                label: label,
                value: value
            }))

    signal chosen(var service)

    spacing: 8

    Repeater {
        model: root.services

        AbstractButton {
            id: tile

            required property var modelData

            implicitWidth: Theme.size(96)
            implicitHeight: Theme.size(68)
            Accessible.name: "Add " + modelData.label
            Keys.onReturnPressed: clicked()
            Keys.onEnterPressed: clicked()
            onClicked: root.chosen(modelData)

            contentItem: Item {
                ServiceIcon {
                    anchors.horizontalCenter: parent.horizontalCenter
                    y: Theme.size(10)
                    service: tile.modelData.value
                }

                Caption {
                    anchors.horizontalCenter: parent.horizontalCenter
                    y: Theme.size(41)
                    text: tile.modelData.label
                }
            }

            background: Rectangle {
                radius: Theme.radius
                color: tile.hovered || tile.down ? Theme.controlHover : Theme.control
                border.width: tile.visualFocus ? 2 : 0
                border.color: Theme.text
            }
        }
    }
}
