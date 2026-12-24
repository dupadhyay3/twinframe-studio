import QtQuick
import QtQuick.Layouts

// Asks before something that cannot be taken back easily.
Sheet {
    id: root

    property string question
    property string action
    property bool dangerous: true

    signal confirmed

    bodyWidth: Theme.size(460)

    ColumnLayout {
        width: parent.width
        spacing: 20

        Caption {
            Layout.fillWidth: true
            text: root.question
            wrapMode: Text.WordWrap
        }

        RowLayout {
            Layout.alignment: Qt.AlignRight
            spacing: 8

            TextButton {
                text: "Cancel"
                focus: true
                onClicked: root.closed()
            }

            TextButton {
                text: root.action
                colour: root.dangerous ? Theme.live : Theme.accent
                onClicked: {
                    // Closing removes this page, and nothing here would run after that.
                    root.confirmed();
                    root.closed();
                }
            }
        }
    }
}
