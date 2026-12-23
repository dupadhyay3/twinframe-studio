import QtQuick
import QtQuick.Layouts

// Covers the window while the user does one thing.
FocusScope {
    id: root

    required property string title
    property int bodyWidth: Theme.size(720)
    property bool closable: true
    default property alias content: body.data

    signal closed

    focus: true
    Keys.onEscapePressed: {
        if (closable) {
            closed();
        }
    }

    Rectangle {
        anchors.fill: parent
        color: Theme.window

        // Keeps clicks and tooltips from what is behind.
        MouseArea {
            anchors.fill: parent
            hoverEnabled: true
        }
    }

    ColumnLayout {
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.top: parent.top
        anchors.bottom: parent.bottom
        anchors.topMargin: 24
        anchors.bottomMargin: 24
        width: Math.min(root.bodyWidth, parent.width - 48)
        spacing: 16

        RowLayout {
            Caption {
                Layout.fillWidth: true
                text: root.title
                font.pixelSize: Theme.title
                font.weight: Font.DemiBold
                Accessible.role: Accessible.Heading
                Accessible.name: text
            }

            IconButton {
                visible: root.closable
                iconName: "close"
                help: "Close"
                onClicked: root.closed()
            }
        }

        Item {
            id: body

            Layout.fillWidth: true
            Layout.fillHeight: true
        }
    }
}
