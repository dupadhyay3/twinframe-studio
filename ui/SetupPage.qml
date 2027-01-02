import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

// Gets a new user to a first stream (UI-02, UX-01).
Sheet {
    id: root

    property int step: 0
    property string mode: Backend.settings.mode

    signal settingsRequested(var service)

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
    bodyWidth: Theme.size(step === 2 ? 860 : 560)

    ColumnLayout {
        anchors.fill: parent
        spacing: 16

        Caption {
            text: "Step " + (root.step + 1) + " of 4"
            quiet: true
        }

        RowLayout {
            // Only as high as needed, so that the buttons are below the rest.
            Layout.fillHeight: true
            Layout.minimumHeight: 0
            Layout.fillWidth: true
            Layout.preferredHeight: parts.implicitHeight
            Layout.maximumHeight: root.step === 2 ? Number.POSITIVE_INFINITY : parts.implicitHeight
            spacing: 20

            ScrollView {
                id: scroll

                Layout.fillWidth: true
                Layout.fillHeight: true
                Layout.preferredWidth: 1
                contentWidth: availableWidth
                clip: true

                ColumnLayout {
                    id: parts

                    width: scroll.availableWidth - (scroll.contentHeight > scroll.height ? 14 : 0)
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

                    SetupPicture {
                        visible: root.step === 2
                        mode: root.mode
                        Layout.fillWidth: true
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
                        text: "Choose your channel. Next you sign in or paste its stream key. You can also do this later in Settings, and record without one."
                        wrapMode: Text.WordWrap
                    }

                    ServiceTiles {
                        visible: root.step === 3
                        Layout.fillWidth: true
                        onChosen: service => {
                            Backend.run("finishSetup");
                            root.settingsRequested(service);
                        }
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
                }
            }

            ColumnLayout {
                visible: root.step === 2 && root.width >= Theme.size(700)
                Layout.fillWidth: true
                Layout.fillHeight: true
                Layout.preferredWidth: 1

                PreviewSlot {
                    layoutIndex: root.mode === "vertical" ? 1 : 0
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                }

                Caption {
                    Layout.fillWidth: true
                    text: "Drag something in the picture to move it, or its corner to resize it." + (root.mode === "both" ? " You can change the vertical one later." : "")
                    quiet: true
                    wrapMode: Text.WordWrap
                }
            }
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
                visible: root.step < 3
                text: "Skip setup"
                onClicked: {
                    Backend.run("finishSetup");
                    root.closed();
                }
            }

            TextButton {
                readonly property bool lacksTest: root.step === 1 && (!Backend.hardwareTest || Backend.hardwareTest.isRunning)

                text: root.step === 3 ? "Finish without a channel" : lacksTest ? "Skip the test" : root.step === 1 ? "Use these settings" : "Next"
                colour: root.step === 3 || lacksTest ? Theme.control : Theme.accent
                onClicked: {
                    if (root.step === 0) {
                        root.saveMode();
                    } else if (root.step === 1) {
                        Backend.run("endHardwareTest", {
                            apply: !lacksTest
                        });
                    }
                    if (root.step < 3) {
                        root.step += 1;
                    } else {
                        Backend.run("finishSetup");
                        root.closed();
                    }
                }
            }
        }

        Item {
            visible: root.step !== 2
            Layout.fillHeight: true
        }
    }
}
