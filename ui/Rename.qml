import QtQuick

// A name that can be changed in place, with a double click or F2 in its row.
Item {
    id: root

    required property string name
    // Shown after the name, but not part of it.
    property string note
    property bool editing: false

    signal renamed(string name)

    function edit(): void {
        field.text = name;
        editing = true;
        field.forceActiveFocus();
        field.selectAll();
    }

    implicitHeight: Theme.size(28)

    Caption {
        anchors.fill: parent
        visible: !root.editing
        text: root.name + (root.note ? " (" + root.note + ")" : "")
    }

    Field {
        id: field

        anchors.fill: parent
        visible: root.editing
        topPadding: 2
        bottomPadding: 2
        Accessible.name: "New name"
        onEditingFinished: {
            if (root.editing) {
                root.editing = false;
                if (text !== root.name) {
                    root.renamed(text);
                }
            }
        }
        Keys.onEscapePressed: root.editing = false
    }
}
