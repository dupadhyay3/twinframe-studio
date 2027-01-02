import QtQuick
import QtQuick.Layouts

// Covers the window while the user does one thing.
FocusScope {
    id: root

    required property string title
    property int bodyWidth: Theme.size(720)
    property bool closable: true
    // Whether leaving would lose something.
    property bool hasChanges: false
    // What to do after the question about the changes, or null.
    property var leaving: null
    default property alias content: body.data

    signal closed
    // Saves, and then does this if nothing was wrong.
    signal saveRequested(var then)
    signal changesDropped

    // Asks first if something is not saved.
    function leave(then: var): void {
        // Finishes a field that is still being edited.
        idle.forceActiveFocus();
        if (hasChanges) {
            leaving = then;
            keep.forceActiveFocus();
        } else {
            then();
        }
    }

    function stay(): void {
        leaving = null;
        // The hidden button would get no keys.
        idle.forceActiveFocus();
    }

    focus: true
    Keys.onEscapePressed: {
        if (leaving) {
            stay();
        } else if (closable) {
            leave(closed);
        }
    }

    Rectangle {
        anchors.fill: parent
        color: Theme.window

        // Has the focus when no control should.
        Item {
            id: idle
        }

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
                onClicked: root.leave(root.closed)
            }
        }

        Item {
            id: body

            Layout.fillWidth: true
            Layout.fillHeight: true
            enabled: root.leaving === null
            opacity: enabled ? 1 : 0.5
        }

        Rectangle {
            visible: root.leaving !== null
            Layout.fillWidth: true
            implicitHeight: question.implicitHeight + 20
            radius: Theme.radius
            color: Theme.panel
            border.width: 1
            border.color: Theme.warning

            GridLayout {
                id: question

                anchors.fill: parent
                anchors.margins: 10
                columns: root.width < Theme.size(600) ? 1 : 2

                Caption {
                    Layout.fillWidth: true
                    text: "Some changes are not saved."
                    wrapMode: Text.WordWrap
                    Accessible.role: Accessible.AlertMessage
                    Accessible.name: text
                }

                RowLayout {
                    spacing: 8

                    TextButton {
                        id: keep

                        text: "Keep editing"
                        onClicked: root.stay()
                    }

                    TextButton {
                        text: "Do not save"
                        onClicked: {
                            const then = root.leaving;
                            root.stay();
                            root.changesDropped();
                            then();
                        }
                    }

                    TextButton {
                        text: "Save changes"
                        colour: Theme.accent
                        onClicked: {
                            const then = root.leaving;
                            root.stay();
                            root.saveRequested(then);
                        }
                    }
                }
            }
        }
    }
}
