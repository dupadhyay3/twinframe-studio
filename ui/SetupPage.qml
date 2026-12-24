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

    // Also when the page closes in the middle of the test.
    Component.onDestruction: Backend.run("endHardwareTest", {
        apply: false
    })

    title: ["What do you want to make?", "Test your computer", "Add your screen and sound", "Where do you want to stream?"][step]
    closable: false
    bodyWidth: Theme.size(560)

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

        HardwareTest {
            visible: root.step === 1
            Layout.fillWidth: true
        }

        Caption {
            visible: root.step === 2
            Layout.fillWidth: true
            text: "In the main window, press + next to Sources to add your screen or camera. Drag a source in the preview to move it, or drag a corner to resize it."
            wrapMode: Text.WordWrap
        }

        SetupSound {
            active: root.step === 2
            visible: active
            Layout.fillWidth: true
        }

        TextButton {
            visible: root.step === 2
            text: "Bring my scenes from OBS Studio"
            onClicked: Backend.importFromObs(() => root.step = 3)
        }

        Caption {
            visible: root.step === 3
            Layout.fillWidth: true
            text: "Add your channel and its stream key now, or later in Settings. You can record without one."
            wrapMode: Text.WordWrap
        }

        TextButton {
            visible: root.step === 3
            text: "Bring my channel and quality from OBS Studio"
            help: "Choose basic.ini in the folder of your OBS profile"
            onClicked: Backend.importProfileFromObs(() => {
                Backend.run("finishSetup");
                root.closed();
            })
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
                text: root.step === 3 ? "Later" : "Skip setup"
                onClicked: {
                    Backend.run("finishSetup");
                    root.closed();
                }
            }

            TextButton {
                text: root.step === 3 ? "Add my channel" : root.step === 1 && Backend.hardwareTest && !Backend.hardwareTest.isRunning ? "Use these settings" : "Next"
                colour: Theme.accent
                onClicked: {
                    if (root.step === 0) {
                        root.saveMode();
                    } else if (root.step === 1) {
                        Backend.run("endHardwareTest", {
                            apply: true
                        });
                    }
                    if (root.step < 3) {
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
