import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

// A kind of source that can be added, with what it is for.
AbstractButton {
    id: root

    property string iconName
    property string note

    // The text wraps to what the page gives.
    implicitWidth: Theme.size(180)
    implicitHeight: Theme.size(60)
    Accessible.name: text
    Accessible.description: note
    Keys.onReturnPressed: clicked()
    Keys.onEnterPressed: clicked()

    background: Rectangle {
        radius: Theme.radius
        color: root.hovered || root.down ? Theme.controlHover : Theme.control
        border.width: root.visualFocus ? 2 : 0
        border.color: Theme.text
    }

    contentItem: RowLayout {
        spacing: 10

        Icon {
            Layout.leftMargin: 12
            name: root.iconName
        }

        ColumnLayout {
            Layout.fillWidth: true
            Layout.rightMargin: 8
            spacing: 0

            Caption {
                Layout.fillWidth: true
                text: root.text
                font.weight: Font.Medium
                maximumLineCount: root.note === "" ? 2 : 1
                wrapMode: Text.WordWrap
                elide: Text.ElideRight
            }

            Caption {
                Layout.fillWidth: true
                visible: root.note !== ""
                text: root.note
                quiet: true
                font.pixelSize: Theme.small
                maximumLineCount: 2
                wrapMode: Text.WordWrap
                elide: Text.ElideRight
            }
        }
    }
}
