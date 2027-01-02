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
    // What the app asks, or null.
    property var question: null
    // The channel that the first setup starts in Settings, or null.
    property var wantedService: null
    // The sizes of the panels when a drag started.
    property var before: []
    readonly property bool showInspector: Backend.selected !== null || Backend.form !== null
    readonly property bool isNarrow: width < Theme.size(1100)
    // The tooltip can need a window, which is not there at first.
    property var tooltipColours: null

    Window.onWindowChanged: tooltipColours = ToolTip.toolTip?.palette ?? null

    function ask(title: string, text: string, action: string, then: var): void {
        question = {
            title: title,
            text: text,
            action: action,
            then: then
        };
    }

    // Opens a page. An open one can hold something that is not saved.
    function go(next: Component): void {
        if (pages.item instanceof Sheet) {
            (pages.item as Sheet).leave(() => page = next);
        } else {
            page = next;
        }
    }

    function answer(confirmed: bool): void {
        const then = question.then;
        question = null;
        if (page) {
            (pages.item as FocusScope).forceActiveFocus();
        }
        if (confirmed) {
            then();
        }
    }

    function open(name: string): void {
        page = {
            palette: palettePage,
            source: addSourcePage,
            sound: addSoundPage,
            details: detailsPage,
            outputs: outputsPage,
            settings: settingsPage,
            hotkeys: hotkeysPage,
            plugins: pluginsPage,
            log: logPage,
            performance: performancePage,
            pages: pagesPage
        }[name];
    }

    // The sizes that the user chose, or the usual ones. A drag ends each
    // binding of the split view, so they are set again when something changes.
    function placePanels(): void {
        const chosen = Backend.panels;
        const most = root.width * 0.36;
        left.SplitView.preferredWidth = Math.min(most, chosen.left || Theme.size(isNarrow ? 200 : 240));
        inspector.SplitView.preferredWidth = Math.min(most, chosen.right || Theme.size(isNarrow ? 260 : 300));
        scenes.SplitView.preferredHeight = Math.min(root.height * 0.6, chosen.scenes || root.height * 0.34);
        mixer.SplitView.preferredHeight = Math.min(root.height * 0.5, chosen.mixer || Math.min(Theme.size(220), Theme.size(48 + 40 * Math.max(2, Backend.mixer.length + (Backend.mixer.some(sound => sound.sameAs !== null) ? 1 : 0)))));
    }

    function keepSizes(isResizing: bool): void {
        if (isResizing) {
            before = [left.width, inspector.width, scenes.height, mixer.height];
            return;
        }
        // Only what was dragged, so that the others still adapt to the window.
        const pick = (index, now, old) => Math.abs(now - before[index]) > 1 ? Math.round(now) : old;
        const old = Backend.panels;
        Backend.run("setPanels", {
            left: pick(0, left.width, old.left),
            right: pick(1, inspector.width, old.right),
            scenes: pick(2, scenes.height, old.scenes),
            mixer: pick(3, mixer.height, old.mixer)
        });
    }

    onWidthChanged: Qt.callLater(placePanels)
    onHeightChanged: Qt.callLater(placePanels)

    // Asks before the stream ends.
    function confirmEnd(): void {
        const end = () => Backend.run("endLive");
        const delay = Backend.settings.delay_seconds;
        if (Backend.streams.every(stream => stream.state === "stopping")) {
            root.ask("End the stream now?", delay > 0 ? "Your viewers will miss what the delay still holds." : "Your viewers can miss the last moments.", "End now", end);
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
            onSettingsRequested: root.go(settingsPage)
            onOutputsRequested: root.go(outputsPage)
            onDetailsRequested: root.go(detailsPage)
            onConfirmEndRequested: root.confirmEnd()
        }

        Item {
            Layout.fillWidth: true
            Layout.fillHeight: true

            Panels {
                anchors.fill: parent
                anchors.margins: Theme.gap
                enabled: root.page === null && root.question === null
                onResizingChanged: root.keepSizes(resizing)

                Panels {
                    id: left

                    visible: !Backend.compact
                    orientation: Qt.Vertical
                    SplitView.minimumWidth: Math.min(Theme.size(180), root.width / 4)
                    onResizingChanged: root.keepSizes(resizing)

                    ScenesPanel {
                        id: scenes

                        SplitView.minimumHeight: Math.min(Theme.size(170), root.height * 0.3)
                        onRemoveRequested: scene => root.ask("Delete the scene?", "This deletes \"" + scene.name + "\" with both layouts. You can undo it.", "Delete", () => Backend.run("removeScene", {
                                    scene: scene.id
                                }))
                    }

                    SourcesPanel {
                        SplitView.fillHeight: true
                        SplitView.minimumHeight: Math.min(Theme.size(170), root.height * 0.3)
                        onAddRequested: root.page = addSourcePage
                        onCreateVerticalRequested: root.ask("Replace the vertical layout?", "The vertical layout is made again from the horizontal one. You can undo it.", "Replace", () => Backend.run("createVertical", {
                                replace: true
                            }))
                    }
                }

                Panels {
                    orientation: Qt.Vertical
                    SplitView.fillWidth: true
                    SplitView.minimumWidth: 240
                    onResizingChanged: root.keepSizes(resizing)

                    PreviewArea {
                        SplitView.fillHeight: true
                        SplitView.minimumHeight: 160
                        covered: root.page !== null
                    }

                    Mixer {
                        id: mixer

                        visible: !Backend.compact || root.height > Theme.size(540)
                        SplitView.minimumHeight: Theme.size(80)
                        onAddRequested: root.page = addSoundPage
                    }
                }

                Inspector {
                    id: inspector

                    visible: root.showInspector && !Backend.compact
                    SplitView.minimumWidth: Math.min(Theme.size(240), root.width * 0.38)
                }
            }

            Loader {
                id: pages

                anchors.fill: parent
                enabled: root.question === null
                focus: active
                active: root.page !== null
                sourceComponent: root.page
                onLoaded: (item as FocusScope).forceActiveFocus()
            }
        }

        Loader {
            Layout.fillWidth: true
            active: root.question !== null
            visible: active
            focus: active
            sourceComponent: Question {
                focus: true
                title: root.question?.title ?? ""
                text: root.question?.text ?? ""
                action: root.question?.action ?? ""
                onConfirmed: root.answer(true)
                onClosed: root.answer(false)
            }
            onLoaded: (item as FocusScope).forceActiveFocus()
        }

        // Below the rest, so that nothing moves away from under the mouse. The
        // previews are windows of their own, so nothing can lie over them.
        Rectangle {
            Layout.fillWidth: true
            visible: Backend.message !== null
            implicitHeight: Math.max(message.implicitHeight + 16, messageRow.implicitHeight + 8)
            color: Backend.message?.isError ? Theme.error : Theme.control

            RowLayout {
                id: messageRow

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

                TextButton {
                    readonly property string target: Backend.message?.page ?? ""

                    // An open page can hold something that is not saved.
                    visible: target !== "" && root.page === null
                    text: target === "plugins" ? "Open Plugins" : "Open Settings"
                    onClicked: {
                        root.open(target);
                        Backend.run("dismissMessage");
                    }
                }

                IconButton {
                    iconName: "close"
                    help: "Hide this message"
                    onClicked: Backend.run("dismissMessage")
                }
            }

            Timer {
                readonly property int shown: Backend.message?.isError === false ? Backend.message.id : 0

                interval: 6000
                // Each message gets the whole time.
                onShownChanged: shown > 0 ? restart() : stop()
                onTriggered: Backend.run("dismissMessage")
            }
        }

        StatusBar {
            Layout.fillWidth: true
            canOpen: root.page === null
            onOpened: root.page = performancePage
            onStreamsRequested: root.go(outputsPage)
        }
    }

    // All controls share one tooltip.
    Binding {
        target: root.tooltipColours
        property: "toolTipBase"
        value: Theme.control
    }

    Binding {
        target: root.tooltipColours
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

        function onPanelsChanged(): void {
            root.placePanels();
        }

        function onMixerChanged(): void {
            Qt.callLater(root.placePanels);
        }

        function onLookChanged(): void {
            Qt.callLater(root.placePanels);
        }

        function onPageRequested(name: string): void {
            // A page can hold something that is not saved.
            if (root.page === null) {
                root.open(name);
            }
        }
    }

    Component {
        id: palettePage

        PalettePage {
            onClosed: root.page = null
            onConfirmEndRequested: {
                root.page = null;
                root.confirmEnd();
            }
            onPageRequested: name => root.open(name)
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
            wantedService: root.wantedService
            Component.onDestruction: root.wantedService = null
            onClosed: root.page = null
            onSetupRequested: root.page = setupPage
            onLogRequested: root.page = logPage
            onHotkeysRequested: root.page = hotkeysPage
            onPluginsRequested: root.page = pluginsPage
        }
    }

    Component {
        id: detailsPage

        DetailsPage {
            onClosed: root.page = null
            onSettingsRequested: root.page = settingsPage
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
        id: pagesPage

        PagesPage {
            onClosed: root.page = null
        }
    }

    Component {
        id: performancePage

        PerformancePage {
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
            onSettingsRequested: service => {
                root.wantedService = service;
                root.page = settingsPage;
            }
        }
    }
}
