import QtQuick
import QtQuick.Layouts

// Gets a new user to a first stream (UI-02, UX-01).
Sheet {
    id: root

    property int step: 0
    property string mode: Backend.settings.mode

    signal settingsRequested

    function saveMode(): void {
        Backend.run("saveSettings", {
            settings: Object.assign({}, Backend.settings, {
                mode: mode
            }),
            keys: []
        });
    }

    title: ["What do you want to make?", "Add your screen and sound", "Where do you want to stream?"][step]
    closable: false
    bodyWidth: 560

    ColumnLayout {
        width: parent.width
        spacing: 20

        ColumnLayout {
            visible: root.step === 0
            spacing: 14

            Segments {
                Layout.fillWidth: true
                options: [
                    {
                        label: "Horizontal",
                        value: "horizontal"
                    },
                    {
                        label: "Vertical",
                        value: "vertical"
                    },
                    {
                        label: "Both",
                        value: "both"
                    }
                ]
                value: root.mode
                onChosen: value => root.mode = value
            }

            Caption {
                Layout.fillWidth: true
                text: ({
                        horizontal: "A wide picture, for YouTube, Twitch and computers.",
                        vertical: "A tall picture, for phones, Shorts and Reels.",
                        both: "A wide and a tall stream at the same time. This needs a stronger computer."
                    })[root.mode]
                quiet: true
                wrapMode: Text.WordWrap
            }
        }

        Caption {
            visible: root.step === 1
            Layout.fillWidth: true
            text: "In the main window, press + next to Sources to add your screen or camera, and + next to Audio to add your microphone.\n\nDrag a source in the preview to move it, or drag a corner to resize it."
            wrapMode: Text.WordWrap
        }

        TextButton {
            visible: root.step === 1
            text: "Bring my scenes from OBS Studio"
            onClicked: Backend.importFromObs(() => root.step = 2)
        }

        Caption {
            visible: root.step === 2
            Layout.fillWidth: true
            text: "Add your channel and its stream key now, or later in Settings. You can record without one."
            wrapMode: Text.WordWrap
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: 8

            TextButton {
                visible: root.step > 0
                text: "Back"
                onClicked: root.step -= 1
            }

            Item {
                Layout.fillWidth: true
            }

            TextButton {
                text: root.step === 2 ? "Later" : "Skip setup"
                onClicked: {
                    Backend.run("finishSetup");
                    root.closed();
                }
            }

            TextButton {
                text: root.step === 2 ? "Add my channel" : "Next"
                colour: Theme.accent
                onClicked: {
                    if (root.step === 0) {
                        root.saveMode();
                    }
                    if (root.step < 2) {
                        root.step += 1;
                    } else {
                        Backend.run("finishSetup");
                        root.settingsRequested();
                    }
                }
            }
        }
    }
}
