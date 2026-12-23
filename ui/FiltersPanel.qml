pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts

// The sound options and filters of a source (AUD-03, AUD-04, VID-02).
ColumnLayout {
    id: root

    readonly property var about: Backend.about ?? {
        source: 0,
        hasAudio: false,
        syncOffsetMs: 0,
        monitored: false,
        tracks: [],
        filters: [],
        filterChoices: []
    }

    spacing: 8

    Rectangle {
        Layout.fillWidth: true
        Layout.preferredHeight: 1
        color: Theme.line
    }

    Check {
        visible: root.about.hasAudio
        Layout.fillWidth: true
        text: "Let me hear it"
        checked: root.about.monitored
        onToggled: Backend.run("setMonitored", {
            source: root.about.source,
            on: checked
        })
    }

    RowLayout {
        visible: root.about.hasAudio
        Layout.fillWidth: true

        Caption {
            Layout.fillWidth: true
            text: "Delay the sound (ms)"
            quiet: true
        }

        NumberField {
            Layout.preferredWidth: Theme.size(74)
            number: root.about.syncOffsetMs
            minimum: -950
            maximum: 20000
            Accessible.name: "Delay the sound in milliseconds"
            onEntered: number => Backend.run("setSyncOffset", {
                    source: root.about.source,
                    ms: Math.round(number)
                })
        }
    }

    // The first track is what viewers hear; the others are for editing later.
    Caption {
        visible: root.about.hasAudio
        Layout.fillWidth: true
        text: "Recording tracks. Streams and players use track 1."
        quiet: true
        wrapMode: Text.WordWrap
    }

    RowLayout {
        visible: root.about.hasAudio
        spacing: 4

        Repeater {
            model: root.about.tracks.length

            Check {
                required property int index

                text: String(index + 1)
                checked: root.about.tracks[index] ?? false
                Accessible.name: "Track " + text
                onToggled: Backend.run("setTrack", {
                    source: root.about.source,
                    track: index,
                    on: checked
                })
            }
        }
    }

    Caption {
        text: "Filters"
        font.weight: Font.DemiBold
    }

    Repeater {
        model: root.about.filters.length

        RowLayout {
            id: row

            required property int index
            readonly property var filter: root.about.filters[index] ?? {
                id: 0,
                name: "",
                enabled: false
            }

            function send(name: string, values: var): void {
                Backend.run(name, Object.assign({
                    source: root.about.source,
                    filter: filter.id
                }, values));
            }

            Layout.fillWidth: true
            spacing: 0

            Check {
                checked: row.filter.enabled
                Accessible.name: "Use " + row.filter.name
                onToggled: row.send("setFilterEnabled", {
                    on: checked
                })
            }

            Caption {
                Layout.fillWidth: true
                text: row.filter.name
            }

            IconButton {
                visible: row.index > 0
                iconName: "up"
                help: "Apply it earlier"
                onClicked: row.send("moveFilterUp", {})
            }

            IconButton {
                iconName: "settings"
                help: "Settings of " + row.filter.name
                onClicked: row.send("openFilter", {})
            }

            IconButton {
                iconName: "remove"
                help: "Remove " + row.filter.name
                onClicked: row.send("removeFilter", {})
            }
        }
    }

    Choice {
        Layout.fillWidth: true
        options: root.about.filterChoices
        value: null
        displayText: "Add a filter"
        Accessible.name: "Add a filter"
        onChosen: value => Backend.run("addFilter", {
                source: root.about.source,
                kind: value,
                label: root.about.filterChoices.find(choice => choice.value === value).label
            })
    }
}
