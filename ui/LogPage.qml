import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

// The end of the log file (UX-11).
Sheet {
    id: root

    title: "Log"
    bodyWidth: Theme.size(1100)
    Component.onCompleted: Backend.run("readLog")

    ColumnLayout {
        anchors.fill: parent
        spacing: 12

        ScrollView {
            id: view

            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true

            TextArea {
                id: area

                readOnly: true
                text: Backend.log
                color: Theme.text
                font.family: Theme.fixedFont
                font.pixelSize: Theme.small
                textFormat: TextEdit.PlainText
                wrapMode: TextArea.Wrap
                Accessible.name: "Log"
                // Starts at the newest line.
                onTextChanged: cursorPosition = length

                background: Rectangle {
                    radius: Theme.radius
                    color: Theme.panel
                    border.color: area.activeFocus ? Theme.accent : Theme.line
                }
            }
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: 8

            TextButton {
                text: "Refresh"
                onClicked: Backend.run("readLog")
            }

            TextButton {
                text: "Copy all"
                onClicked: {
                    area.selectAll();
                    area.copy();
                    area.deselect();
                }
            }

            TextButton {
                text: "Open the folder"
                help: Backend.logFolder
                onClicked: Backend.openFolder(Backend.logFolder)
            }
        }
    }
}
