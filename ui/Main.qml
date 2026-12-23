pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

Rectangle {
    id: root

    // The bridge connects to this.
    readonly property QtObject backend: Backend
    // The page over the main screen, or null.
    property Component page: null
    property var question: ({})
    readonly property bool showInspector: Backend.selected !== null || Backend.form !== null
    readonly property bool isNarrow: width < Theme.size(1100)

    function ask(title: string, text: string, action: string, then: var): void {
        question = {
            title: title,
            text: text,
            action: action,
            then: then
        };
        page = confirmPage;
    }

    // Asks before the stream ends.
    function confirmEnd(): void {
        const end = () => Backend.run("endLive");
        const delay = Backend.settings.delay_seconds;
        if (delay > 0 && Backend.streams.every(stream => stream.state === "stopping")) {
            root.ask("End the stream now?", "Your viewers will miss what the delay still holds.", "End now", end);
        } else {
            root.ask("End the stream?", delay > 0 ? "Your viewers still see the last " + delay + " seconds. Then the stream ends." : "Your viewers will see that the stream has ended.", "End stream", end);
        }
    }

    color: Theme.window

    ColumnLayout {
        anchors.fill: parent
        spacing: 0

        TopBar {
            Layout.fillWidth: true
            onSettingsRequested: root.page = settingsPage
            onOutputsRequested: root.page = outputsPage
            onConfirmEndRequested: root.confirmEnd()
        }

        Rectangle {
            Layout.fillWidth: true
            visible: Backend.message !== null
            implicitHeight: message.implicitHeight + 16
            color: Backend.message?.isError ? Theme.error : Theme.control

            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: 14
                anchors.rightMargin: 8

                Caption {
                    id: message

                    Layout.fillWidth: true
                    text: Backend.message?.text ?? ""
                    wrapMode: Text.Wrap
                    Accessible.role: Accessible.AlertMessage
                    Accessible.name: text
                }

                TextButton {
                    readonly property string suggestion: Backend.message?.suggestion ?? ""

                    visible: suggestion !== ""
                    text: "Use " + suggestion
                    help: "Changes the settings when the stream and recording have ended"
                    onClicked: Backend.run("useLighterSettings")
                }

                IconButton {
                    iconName: "close"
                    help: "Hide this message"
                    onClicked: Backend.run("dismissMessage")
                }
            }

            Timer {
                running: Backend.message !== null && !Backend.message.isError
                interval: 6000
                onTriggered: Backend.run("dismissMessage")
            }
        }

        Item {
            Layout.fillWidth: true
            Layout.fillHeight: true

            RowLayout {
                anchors.fill: parent
                anchors.margins: Theme.gap
                spacing: Theme.gap
                enabled: root.page === null

                ColumnLayout {
                    Layout.preferredWidth: Theme.size(root.isNarrow ? 200 : 240)
                    Layout.maximumWidth: Layout.preferredWidth
                    Layout.fillHeight: true
                    spacing: Theme.gap

                    ScenesPanel {
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        Layout.preferredHeight: 2
                        onRemoveRequested: scene => root.ask("Delete the scene?", "This deletes \"" + scene.name + "\" with both layouts. You can undo it.", "Delete", () => Backend.run("removeScene", {
                                    scene: scene.id
                                }))
                    }

                    SourcesPanel {
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        Layout.preferredHeight: 3
                        onAddRequested: root.page = addSourcePage
                        onCreateVerticalRequested: root.ask("Replace the vertical layout?", "The vertical layout is made again from the horizontal one. You can undo it.", "Replace", () => Backend.run("createVertical", {
                                replace: true
                            }))
                    }
                }

                ColumnLayout {
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    spacing: Theme.gap

                    PreviewArea {
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        covered: root.page !== null
                    }

                    Mixer {
                        Layout.fillWidth: true
                        Layout.preferredHeight: Math.min(Theme.size(220), Theme.size(48 + 40 * Math.max(2, Backend.mixer.length)))
                        onAddRequested: root.page = addSoundPage
                    }
                }

                Inspector {
                    visible: root.showInspector
                    Layout.preferredWidth: Theme.size(root.isNarrow ? 260 : 300)
                    Layout.maximumWidth: Layout.preferredWidth
                    Layout.fillHeight: true
                }
            }

            Loader {
                anchors.fill: parent
                focus: active
                active: root.page !== null
                sourceComponent: root.page
                onLoaded: (item as FocusScope).forceActiveFocus()
            }
        }

        StatusBar {
            Layout.fillWidth: true
        }
    }

    // All controls share one tooltip.
    Binding {
        target: root.ToolTip.toolTip.palette
        property: "toolTipBase"
        value: Theme.control
    }

    Binding {
        target: root.ToolTip.toolTip.palette
        property: "toolTipText"
        value: Theme.text
    }

    Connections {
        target: Backend

        function onStartedChanged(): void {
            if (!Backend.setupDone) {
                root.page = setupPage;
            }
        }

        function onPaletteRequested(): void {
            // A page can hold something that is not saved.
            if (root.page === null) {
                root.page = palettePage;
            }
        }
    }

    Component {
        id: palettePage

        PalettePage {
            onClosed: root.page = null
            onConfirmEndRequested: root.confirmEnd()
            onPageRequested: name => root.page = {
                    source: addSourcePage,
                    sound: addSoundPage,
                    outputs: outputsPage,
                    settings: settingsPage,
                    hotkeys: hotkeysPage,
                    plugins: pluginsPage,
                    log: logPage
                }[name]
        }
    }

    Component {
        id: addSourcePage

        AddSourcePage {
            onClosed: root.page = null
        }
    }

    Component {
        id: addSoundPage

        AddSourcePage {
            forEveryScene: true
            onClosed: root.page = null
        }
    }

    Component {
        id: settingsPage

        SettingsPage {
            onClosed: root.page = null
            onSetupRequested: root.page = setupPage
            onLogRequested: root.page = logPage
            onHotkeysRequested: root.page = hotkeysPage
            onPluginsRequested: root.page = pluginsPage
        }
    }

    Component {
        id: outputsPage

        OutputsPage {
            onClosed: root.page = null
        }
    }

    Component {
        id: pluginsPage

        PluginsPage {
            onClosed: root.page = null
        }
    }

    Component {
        id: hotkeysPage

        HotkeysPage {
            onClosed: root.page = null
        }
    }

    Component {
        id: logPage

        LogPage {
            onClosed: root.page = null
        }
    }

    Component {
        id: setupPage

        SetupPage {
            onClosed: root.page = null
            onSettingsRequested: root.page = settingsPage
        }
    }

    Component {
        id: confirmPage

        ConfirmPage {
            title: root.question.title
            question: root.question.text
            action: root.question.action
            onClosed: root.page = null
            onConfirmed: root.question.then()
        }
    }
}
