import QtQuick
import QtQuick.Layouts

// Opens or creates a scene collection or profile.
RowLayout {
    id: root

    required property string label
    required property var names
    required property string current
    required property string command

    signal opened

    function open(name: string): void {
        Backend.run(command, {
            name: name
        });
        opened();
    }

    Layout.fillWidth: true
    spacing: 8

    Caption {
        Layout.preferredWidth: Theme.size(184)
        text: root.label
    }

    Choice {
        Layout.preferredWidth: Theme.size(180)
        options: root.names.map(name => ({
                    label: name,
                    value: name
                }))
        value: root.current
        Accessible.name: root.label
        onChosen: value => root.open(value)
    }

    Field {
        id: name

        Layout.fillWidth: true
        placeholderText: "New name"
        onAccepted: create.clicked()
    }

    TextButton {
        id: create

        text: "Create"
        enabled: name.text.trim() !== ""
        onClicked: {
            root.open(name.text.trim());
            name.clear();
        }
    }
}
