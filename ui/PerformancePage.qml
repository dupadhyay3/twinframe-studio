pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

// What each source and plugin costs (UX-07).
Sheet {
    id: root

    readonly property var costs: Backend.costs ?? {
        usedMs: 0,
        availableMs: 0,
        sources: []
    }
    readonly property real share: costs.availableMs > 0 ? costs.usedMs / costs.availableMs : 0
    // Sums of the sources, the most expensive first.
    readonly property var plugins: {
        const sums = {};
        for (const source of costs.sources) {
            const name = source.plugin ?? "Unknown";
            sums[name] = sums[name] ?? {
                name: name,
                detail: "",
                processorMs: 0,
                graphicsMs: 0
            };
            sums[name].processorMs += source.processorMs;
            sums[name].graphicsMs += source.graphicsMs;
        }
        return Object.values(sums).sort((a, b) => b.processorMs + b.graphicsMs - a.processorMs - a.graphicsMs);
    }

    readonly property var test: Backend.benchmark

    function result(): string {
        const report = test.report;
        const lost = report.lostPercent.toFixed(2) + "% of the frames were lost";
        const rest = " The processor was busy for " + Math.round(report.cpu ?? 0) + "%, and the app used " + report.memoryMb[0] + " MB of memory at the start and " + report.memoryMb[1] + " MB at the end.";
        return (report.passes ? "Passed: " + lost + ". " : "Not passed: " + lost + ", and at most 0.5% is good. Choose a lower quality or fewer frames per second. ") + "Tested " + test.minutes + (test.minutes === 1 ? " minute of " : " minutes of ") + test.description + "." + rest;
    }

    title: "Performance"
    bodyWidth: Theme.size(720)
    Component.onCompleted: Backend.run("measureCosts", {
        on: true
    })
    Component.onDestruction: Backend.run("measureCosts", {
        on: false
    })

    component Cell: Caption {
        Layout.preferredWidth: Theme.size(90)
        horizontalAlignment: Text.AlignRight
    }

    component Costs: ColumnLayout {
        id: table

        required property string heading
        required property var rows

        Layout.fillWidth: true
        spacing: 6

        RowLayout {
            Layout.fillWidth: true

            Caption {
                Layout.fillWidth: true
                text: table.heading
                font.weight: Font.DemiBold
                Accessible.role: Accessible.Heading
                Accessible.name: text
            }

            Cell {
                text: "Processor"
                quiet: true
            }

            Cell {
                text: "Graphics"
                quiet: true
            }
        }

        Repeater {
            model: table.rows

            RowLayout {
                id: row

                required property var modelData

                Layout.fillWidth: true

                Caption {
                    Layout.maximumWidth: table.width * 0.4
                    text: row.modelData.name
                }

                Caption {
                    Layout.fillWidth: true
                    text: row.modelData.detail
                    quiet: true
                }

                Cell {
                    text: row.modelData.processorMs.toFixed(2) + " ms"
                }

                Cell {
                    text: row.modelData.graphicsMs.toFixed(2) + " ms"
                }
            }
        }
    }

    ScrollView {
        id: scroll

        anchors.fill: parent
        contentWidth: availableWidth
        clip: true

        ColumnLayout {
            width: scroll.availableWidth - 14
            spacing: 14

            Caption {
                Layout.fillWidth: true
                text: root.costs.availableMs > 0 ? "Drawing a frame takes " + root.costs.usedMs.toFixed(1) + " of the " + root.costs.availableMs.toFixed(1) + " ms that there are. " + (root.share < 0.5 ? "There is plenty of room." : root.share < 0.9 ? "There is some room." : "This is too much. Remove what costs the most, or choose fewer frames per second.") : "Measuring"
                wrapMode: Text.WordWrap
            }

            Rectangle {
                Layout.fillWidth: true
                Layout.preferredHeight: 6
                radius: 3
                color: Theme.control

                Rectangle {
                    width: parent.width * Math.min(1, root.share)
                    height: parent.height
                    radius: 3
                    color: root.share < 0.5 ? Theme.good : root.share < 0.9 ? Theme.warning : Theme.live
                }
            }

            Costs {
                heading: "Sources, with their filters"
                rows: root.costs.sources.map(source => Object.assign({
                        detail: [source.filters > 0 ? source.filters + (source.filters === 1 ? " filter" : " filters") : "", source.fps !== null ? source.fps + " pictures per second" : ""].filter(text => text !== "").join(", ")
                    }, source))
            }

            Costs {
                heading: "Plugins and parts of the app"
                rows: root.plugins
            }

            Caption {
                Layout.fillWidth: true
                text: "Time for each frame, on average. A source that is on screen in both layouts counts twice. Sources that are not shown still cost a little."
                quiet: true
                wrapMode: Text.WordWrap
            }

            Caption {
                text: "Long test"
                font.weight: Font.DemiBold
                Accessible.role: Accessible.Heading
                Accessible.name: text
            }

            Caption {
                Layout.fillWidth: true
                text: !root.test ? "Encodes the current scene as for a stream and counts the lost frames. Play your game meanwhile. Nothing is saved or sent." : root.test.isRunning ? "Testing " + root.test.description + ". You can close this page." : root.result()
                wrapMode: Text.WordWrap
            }

            Rectangle {
                visible: root.test?.isRunning ?? false
                Layout.fillWidth: true
                Layout.preferredHeight: 6
                radius: 3
                color: Theme.control

                Rectangle {
                    width: parent.width * (root.test?.progress ?? 0)
                    height: parent.height
                    radius: 3
                    color: Theme.accent
                }
            }

            RowLayout {
                spacing: 8

                Repeater {
                    model: root.test?.isRunning ? [] : [1, 10, 60]

                    TextButton {
                        required property int modelData

                        text: modelData + (modelData === 1 ? " minute" : " minutes")
                        help: "Start a test of this length"
                        onClicked: Backend.run("startBenchmark", {
                            minutes: modelData
                        })
                    }
                }

                TextButton {
                    visible: root.test?.isRunning ?? false
                    text: "Stop the test"
                    onClicked: Backend.run("endBenchmark")
                }
            }
        }
    }
}
