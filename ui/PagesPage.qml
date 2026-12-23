pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

// Chats and other web pages that dock beside the scenes.
Sheet {
    id: root

    readonly property var kinds: [
        {
            value: "twitch",
            label: "Twitch chat",
            hint: "Channel name",
            address: "https://www.twitch.tv/popout/NAME/chat"
        },
        {
            value: "kick",
            label: "Kick chat",
            hint: "Channel name",
            address: "https://kick.com/popout/NAME/chat"
        },
        {
            value: "other",
            label: "Other page",
            hint: "Address, such as example.com/chat",
            address: "NAME"
        }
    ]
    property string kind: "twitch"
    readonly property var chosen: kinds.find(entry => entry.value === kind)

    function add(): void {
        const text = field.text.trim();
        if (text === "") {
            return;
        }
        const isOther = kind === "other";
        const before = Backend.pages.length;
        Backend.run("addPage", {
            name: isOther ? "" : chosen.label + ": " + text,
            address: isOther ? text : chosen.address.replace("NAME", encodeURIComponent(text))
        });
        if (Backend.pages.length > before) {
            field.clear();
        }
    }

    title: "Chat and web pages"
    bodyWidth: Theme.size(640)

    ColumnLayout {
        anchors.fill: parent
        spacing: 12

        Caption {
            Layout.fillWidth: true
            text: Backend.hasBrowser ? "Each page opens beside your scenes. Drag its title to move it, or show and hide it in the Docks menu. Sign in on the page to write in a chat." : "This version of the app cannot show web pages."
            quiet: true
            wrapMode: Text.WordWrap
        }

        RowLayout {
            Layout.fillWidth: true
            enabled: Backend.hasBrowser
            spacing: 8

            Choice {
                options: root.kinds
                value: root.kind
                Accessible.name: "Kind of page"
                onChosen: value => root.kind = value
            }

            Field {
                id: field

                Layout.fillWidth: true
                focus: true
                placeholderText: root.chosen.hint
                Accessible.name: placeholderText
                onAccepted: root.add()
            }

            TextButton {
                text: "Add"
                colour: Theme.accent
                enabled: field.text.trim() !== ""
                onClicked: root.add()
            }
        }

        ListView {
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            model: Backend.pages
            spacing: 8
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar {}

            delegate: RowLayout {
                id: row

                required property var modelData

                width: ListView.view.width - 14
                spacing: 8

                Caption {
                    Layout.maximumWidth: row.width * 0.45
                    text: row.modelData.name
                }

                Caption {
                    Layout.fillWidth: true
                    text: row.modelData.address
                    quiet: true
                }

                IconButton {
                    iconName: "remove"
                    help: "Remove " + row.modelData.name
                    onClicked: Backend.run("removePage", {
                        id: row.modelData.id
                    })
                }
            }
        }
    }
}
