import QtQuick
import QtQuick.Layouts

// A panel with a heading. `actions` go to the right of the heading.
Rectangle {
    id: root

    required property string title
    property alias actions: actionRow.data
    default property alias content: body.data

    color: Theme.panel
    radius: Theme.radius

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: Theme.gap
        spacing: 4

        RowLayout {
            Layout.fillWidth: true
            Layout.preferredHeight: Theme.size(28)
            spacing: 2

            Caption {
                Layout.fillWidth: true
                Layout.leftMargin: 4
                text: root.title
                font.weight: Font.DemiBold
                Accessible.role: Accessible.Heading
                Accessible.name: text
            }

            RowLayout {
                id: actionRow

                spacing: 2
            }
        }

        Item {
            id: body

            Layout.fillWidth: true
            Layout.fillHeight: true
        }
    }
}
