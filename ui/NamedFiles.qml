import QtQuick
import QtQuick.Layouts

// Opens, creates, renames or deletes a scene collection or profile.
RowLayout {
    id: root

    required property string label
    required property var names
    required property string current
    // What the commands call it.
    required property string kind
    property bool renames: false
    property bool deletes: false

    // Waits for the page, which may have something that is not saved.
    property bool waits: false

    signal changeRequested(var then)
    // Another one is open now.
    signal opened

    function send(verb: string, name: string): void {
        const before = current;
        Backend.run(verb + kind, {
            name: name
        });
        // A new name changes nothing in it, and the app can refuse.
        if (verb !== "rename" && current !== before) {
            opened();
        }
    }

    function run(verb: string, name: string): void {
        if (waits && verb !== "rename") {
            changeRequested(() => send(verb, name));
        } else {
            send(verb, name);
        }
    }

    readonly property bool isNarrow: width < Theme.size(600)

    function finish(): void {
        const text = name.text.trim();
        if (text !== "") {
            run(renames ? "rename" : "open", text);
        }
        renames = false;
        name.clear();
    }

    Layout.fillWidth: true
    spacing: 8

    Caption {
        Layout.preferredWidth: root.isNarrow ? Theme.size(100) : Theme.size(184)
        wrapMode: Text.WordWrap
        text: root.label
    }

    Choice {
        Layout.fillWidth: true
        Layout.minimumWidth: Theme.size(70)
        Layout.maximumWidth: Theme.size(180)
        options: root.names.map(name => ({
                    label: name,
                    value: name
                }))
        value: root.current
        enabled: !root.renames && !root.deletes
        Accessible.name: root.label
        onChosen: value => root.run("open", value)
    }

    TextButton {
        visible: !root.renames && !root.deletes
        text: "Rename"
        Accessible.name: "Rename " + root.current
        onClicked: {
            root.renames = true;
            name.text = root.current;
            name.forceActiveFocus();
            name.selectAll();
        }
    }

    TextButton {
        visible: !root.renames && !root.deletes && root.names.length > 1
        text: "Delete"
        Accessible.name: "Delete " + root.current
        onClicked: {
            root.deletes = true;
            keep.forceActiveFocus();
        }
    }

    Field {
        id: name

        visible: !root.deletes
        Layout.fillWidth: true
        placeholderText: "New name"
        onAccepted: root.finish()
    }

    TextButton {
        visible: !root.deletes
        text: root.renames ? "Save name" : "Create"
        enabled: name.text.trim() !== ""
        onClicked: root.finish()
    }

    Caption {
        visible: root.deletes
        Layout.fillWidth: true
        text: "Delete \"" + root.current + "\" for good?"
        wrapMode: Text.WordWrap
    }

    TextButton {
        visible: root.deletes
        text: "Delete"
        colour: Theme.live
        onClicked: {
            root.deletes = false;
            root.run("delete", root.current);
        }
    }

    TextButton {
        id: keep

        visible: root.deletes || root.renames
        text: root.deletes ? "Keep" : "Cancel"
        onClicked: {
            root.deletes = false;
            root.renames = false;
            name.clear();
        }
    }
}
