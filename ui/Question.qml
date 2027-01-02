import QtQuick
import QtQuick.Layouts

// Asks before something that cannot be taken back easily. It is a bar below the
// previews, because nothing can lie over them, and they stay in sight.
FocusScope {
    id: root

    required property string title
    required property string text
    required property string action

    signal confirmed
    signal closed

    implicitHeight: content.implicitHeight + 24
    Accessible.role: Accessible.AlertMessage
    Accessible.name: title + " " + text
    Keys.onEscapePressed: closed()

    Rectangle {
        anchors.fill: parent
        color: Theme.control

        Rectangle {
            width: parent.width
            height: 2
            color: Theme.live
        }
    }

    GridLayout {
        id: content

        anchors.left: parent.left
        anchors.right: parent.right
        anchors.verticalCenter: parent.verticalCenter
        anchors.margins: 16
        columns: root.width < Theme.size(600) ? 1 : 2
        columnSpacing: 16

        ColumnLayout {
            Layout.fillWidth: true
            spacing: 2

            Caption {
                Layout.fillWidth: true
                text: root.title
                font.weight: Font.DemiBold
                wrapMode: Text.WordWrap
            }

            Caption {
                Layout.fillWidth: true
                text: root.text
                wrapMode: Text.WordWrap
            }
        }

        RowLayout {
            Layout.alignment: Qt.AlignRight
            spacing: 8

            TextButton {
                text: "Cancel"
                colour: Theme.window
                focus: true
                onClicked: root.closed()
            }

            TextButton {
                text: root.action
                colour: Theme.live
                onClicked: root.confirmed()
            }
        }
    }
}
