pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

// Works on a copy of the settings, which Save sends.
Sheet {
    id: root

    property var draft: copy()
    property var keys: ({})
    property string section: "stream"
    readonly property bool isNarrow: width < Theme.size(760)
    readonly property var sections: [["Stream", "stream"], ["Quality", "quality"], ["Recording", "recording"], ["Scenes and profile", "scenes"], ["Look", "look"], ["App", "app"]].map(([label, value]) => ({
                label: label,
                value: value
            }))
    // A service for which the page opens with a new channel, or null.
    property var wantedService: null
    readonly property var searched: search.text.toLowerCase().split(" ").filter(word => word !== "")
    readonly property var services: [
        {
            label: "YouTube",
            value: "youtube"
        },
        {
            label: "Twitch",
            value: "twitch"
        },
        {
            label: "Kick",
            value: "kick"
        },
        {
            label: "Restream",
            value: "restream"
        },
        {
            label: "Restream WHIP",
            value: "restreamwhip"
        },
        {
            label: "Facebook",
            value: "facebook"
        },
        {
            label: "Instagram",
            value: "instagram"
        },
        {
            label: "Other server",
            value: "custom"
        }
    ]
    // Where the services show the stream key.
    readonly property var websites: ({
            youtube: {
                text: "Copy the stream key from YouTube Studio. Set the title there too.",
                address: "https://www.youtube.com/live_dashboard"
            },
            twitch: {
                text: "Copy the stream key from the settings of your channel at Twitch. Set the title there too.",
                address: "https://dashboard.twitch.tv/settings/stream"
            },
            kick: {
                text: "Copy the server address and the stream key from your dashboard at Kick. Set the title there too.",
                address: "https://dashboard.kick.com/"
            },
            restream: {
                text: "Copy the stream key from Restream. Set the title there too.",
                address: "https://app.restream.io/"
            },
            facebook: {
                text: "Copy the stream key from Facebook. Set the title and the description there too.",
                address: "https://www.facebook.com/live/producer"
            },
            instagram: {
                text: "Instagram shows a new server address and stream key for each stream. Set the title there too.",
                address: "https://www.instagram.com/"
            },
            restreamwhip: {
                text: "Copy the WHIP stream address from the page of your stream at Restream. It needs no key.",
                address: "https://app.restream.io/"
            }
        })
    readonly property var layouts: [
        {
            label: "Horizontal",
            value: "horizontal"
        },
        {
            label: "Vertical",
            value: "vertical"
        }
    ]
    readonly property var modes: layouts.concat([
        {
            label: "Both",
            value: "both"
        }
    ])
    readonly property var qualities: [1080, 720, 480].map(quality => ({
                label: quality + "p",
                value: quality
            }))

    signal setupRequested
    signal logRequested
    signal hotkeysRequested
    signal pluginsRequested

    function copy(): var {
        return JSON.parse(JSON.stringify(Backend.settings));
    }

    // The app can send the same values in another order.
    function sorted(value: var): var {
        if (Array.isArray(value)) {
            return value.map(sorted);
        }
        return value && typeof value === "object" ? Object.keys(value).sort().map(key => [key, sorted(value[key])]) : value;
    }

    // Whether something with these words belongs to the search (UI-04).
    function shows(words: string): bool {
        const text = words.toLowerCase();
        return searched.every(word => text.includes(word));
    }

    function change(values: var): void {
        draft = Object.assign({}, draft, values);
    }

    function changeOutput(layout: string, values: var): void {
        change({
            [layout]: Object.assign({}, draft[layout], values)
        });
    }

    function changeDestination(index: int, values: var): void {
        change({
            destinations: draft.destinations.map((entry, i) => i === index ? Object.assign({}, entry, values) : entry)
        });
    }

    // Signing in counts at once, so what it is for does too. Another service for a
    // saved channel waits for Save, because its key goes away.
    function changeAccount(index: int, usesAccount: bool): void {
        changeDestination(index, usesAccount ? {
            account: true
        } : {
            account: false,
            second_id: draft.destinations[index].service === "restream" ? draft.destinations[index].second_id : null
        });
        const entry = draft.destinations[index];
        const saved = Backend.settings.destinations;
        const old = saved.find(old => old.id === entry.id);
        if (usesAccount && (!old || old.service === entry.service && !old.account)) {
            Backend.run("saveSettings", {
                settings: Object.assign({}, Backend.settings, {
                    destinations: old ? saved.map(other => other === old ? Object.assign({}, old, {
                            account: true
                        }) : other) : saved.concat([entry])
                }),
                keys: []
            });
        }
    }

    // Shows at once, without Save.
    function changeLook(values: var): void {
        Backend.run("setLook", Object.assign({}, Backend.look, values));
    }

    // Whether the app can sign in to a service, or already has.
    function hasAccount(service: string): bool {
        return Backend.accounts.some(account => account.platform === service && (account.isReady || account.account !== null));
    }

    // Keys belong to the ID, also in other profiles.
    function newId(): real {
        const used = draft.destinations.map(entry => Math.max(entry.id, entry.second_id ?? 0));
        return Math.max(Date.now(), ...used.map(id => id + 1));
    }

    // Both layouts are two streams. At YouTube only the account has the keys.
    function changeLayout(index: int, layout: string): void {
        const isBoth = layout === "both";
        changeDestination(index, isBoth ? {
            second_id: draft.destinations[index].second_id ?? newId(),
            account: draft.destinations[index].service === "youtube" || draft.destinations[index].account
        } : {
            second_id: null,
            layout: layout
        });
        if (isBoth) {
            change({
                mode: "both"
            });
        }
    }

    function addDestination(service: var): void {
        change({
            destinations: draft.destinations.concat([
                {
                    id: newId(),
                    name: service.label,
                    layout: draft.mode === "vertical" ? "vertical" : "horizontal",
                    service: service.value,
                    custom_server: "",
                    enabled: true,
                    account: hasAccount(service.value),
                    second_id: null
                }
            ])
        });
    }

    function save(then: var): void {
        const before = Backend.message?.id;
        Backend.run("saveSettings", {
            settings: draft,
            keys: Object.keys(keys).map(id => [Number(id), keys[id]])
        });
        // Stays open when something is wrong, with the message below it.
        if (Backend.message?.id === before) {
            then();
        }
    }

    onSectionChanged: scroll.contentItem.contentY = 0
    hasChanges: Object.values(keys).some(key => key !== "") || JSON.stringify(sorted(draft)) !== JSON.stringify(sorted(Backend.settings))
    onSaveRequested: then => save(then)
    onChangesDropped: {
        draft = copy();
        keys = {};
    }
    Component.onCompleted: {
        if (wantedService) {
            addDestination(wantedService);
        }
    }

    title: "Settings"
    bodyWidth: Theme.size(940)

    component Row2: GridLayout {
        id: row

        required property string label
        // Other words that people search for.
        property string words
        property bool available: true
        default property alias content: slot.data

        visible: available && root.shows(label + " " + words)
        Layout.fillWidth: true
        columns: root.width < Theme.size(600) ? 1 : 2
        columnSpacing: 12
        rowSpacing: 4

        Caption {
            Layout.preferredWidth: Theme.size(180)
            text: row.label
        }

        RowLayout {
            id: slot

            Layout.fillWidth: true
            spacing: 8
        }
    }

    // One section. A search looks through all of them.
    component Part: ColumnLayout {
        required property string name

        visible: root.section === name || root.searched.length > 0
        Layout.fillWidth: true
        spacing: 10
    }

    component Heading: Caption {
        visible: root.searched.length === 0
        Layout.topMargin: 8
        font.pixelSize: Theme.large
        font.weight: Font.DemiBold
        Accessible.role: Accessible.Heading
        Accessible.name: text
    }

    ColumnLayout {
        anchors.fill: parent
        spacing: 12

        Field {
            id: search

            Layout.fillWidth: true
            placeholderText: "Search the settings"
            Accessible.name: placeholderText
            // What was found starts at the top.
            onTextChanged: scroll.contentItem.contentY = 0
        }

        Choice {
            visible: root.isNarrow && root.searched.length === 0
            Layout.fillWidth: true
            options: root.sections
            value: root.section
            Accessible.name: "Section"
            onChosen: value => root.section = value
        }

        RowLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            spacing: 16

            ColumnLayout {
                visible: !root.isNarrow
                Layout.fillWidth: false
                Layout.preferredWidth: Theme.size(160)
                Layout.alignment: Qt.AlignTop
                spacing: 2

                Repeater {
                    model: root.sections

                    ListRow {
                        id: entry

                        required property var modelData

                        Layout.fillWidth: true
                        isCurrent: root.section === modelData.value && root.searched.length === 0
                        Accessible.name: modelData.label
                        onClicked: {
                            search.clear();
                            root.section = modelData.value;
                        }

                        Caption {
                            anchors.fill: parent
                            anchors.leftMargin: 12
                            text: entry.modelData.label
                        }
                    }
                }
            }

            ScrollView {
                id: scroll

                Layout.fillWidth: true
                Layout.fillHeight: true
                contentWidth: availableWidth
                clip: true

                ColumnLayout {
                    width: scroll.availableWidth - 14
                    spacing: 10

                    Part {
                        name: "stream"

                        Heading {
                            text: "What to stream and record"
                        }

                        Segments {
                            visible: root.shows("What to stream and record: layout, horizontal, vertical, both, portrait")
                            Layout.preferredWidth: Theme.size(360)
                            options: root.modes
                            value: root.draft.mode
                            onChosen: value => root.change({
                                    mode: value
                                })
                        }

                        Heading {
                            text: "Where to stream"
                        }

                        Caption {
                            visible: root.draft.destinations.length === 0 && root.searched.length === 0
                            text: "Add a channel, then sign in or paste its stream key."
                            quiet: true
                        }

                        Repeater {
                            model: root.draft.destinations.length

                            Rectangle {
                                id: card

                                required property int index
                                readonly property var entry: root.draft.destinations[index] ?? {
                                    id: 0,
                                    name: "",
                                    layout: "horizontal",
                                    service: "youtube",
                                    custom_server: "",
                                    enabled: false,
                                    account: false,
                                    second_id: null
                                }

                                readonly property bool hasPlatform: Backend.accounts.some(account => account.platform === entry.service)
                                readonly property bool usesKey: !(hasPlatform && entry.account)

                                visible: root.shows("Where to stream: channel, account, sign in, stream key, server, service, layout " + entry.name)
                                Layout.fillWidth: true
                                implicitHeight: form.implicitHeight + 20
                                radius: Theme.radius
                                color: Theme.panel

                                ColumnLayout {
                                    id: form

                                    anchors.fill: parent
                                    anchors.margins: 10
                                    spacing: 8

                                    RowLayout {
                                        spacing: 8

                                        Check {
                                            checked: card.entry.enabled
                                            Accessible.name: "Use " + card.entry.name
                                            onToggled: root.changeDestination(card.index, {
                                                enabled: checked
                                            })
                                        }

                                        ServiceIcon {
                                            service: card.entry.service
                                        }

                                        Field {
                                            Layout.fillWidth: true
                                            text: card.entry.name
                                            Accessible.name: "Name"
                                            onTextEdited: root.changeDestination(card.index, {
                                                name: text
                                            })
                                        }

                                        Choice {
                                            // For "Restream WHIP".
                                            Layout.preferredWidth: implicitWidth + 14
                                            options: root.services
                                            value: card.entry.service
                                            Accessible.name: "Service"
                                            onChosen: value => {
                                                const known = root.services.some(service => service.label === card.entry.name);
                                                const label = root.services.find(service => service.value === value).label;
                                                root.changeDestination(card.index, Object.assign({
                                                    service: value,
                                                    account: root.hasAccount(value),
                                                    second_id: null
                                                }, known ? {
                                                    name: label
                                                } : {}));
                                            }
                                        }

                                        Choice {
                                            options: ["youtube", "restream"].includes(card.entry.service) ? root.modes : root.layouts
                                            value: card.entry.second_id ? "both" : card.entry.layout
                                            Accessible.name: "Layout"
                                            onChosen: value => root.changeLayout(card.index, value)
                                        }

                                        IconButton {
                                            iconName: "remove"
                                            help: "Remove " + card.entry.name + " and its stream key"
                                            onClicked: root.change({
                                                destinations: root.draft.destinations.filter((_, i) => i !== card.index)
                                            })
                                        }
                                    }

                                    AccountRow {
                                        Layout.fillWidth: true
                                        visible: card.hasPlatform
                                        platform: card.entry.service
                                        usesAccount: card.entry.account
                                        isSaved: Backend.settings.destinations.some(old => old.id === card.entry.id && old.service === card.entry.service && old.account)
                                        onChosen: usesAccount => root.changeAccount(card.index, usesAccount)
                                    }

                                    Caption {
                                        Layout.fillWidth: true
                                        visible: Boolean(card.entry.second_id)
                                        wrapMode: Text.WordWrap
                                        quiet: root.draft.mode === "both"
                                        color: quiet ? Theme.quiet : Theme.warning
                                        text: quiet ? (card.entry.service === "restream" ? "Sends both layouts to Restream. Choose on its website, before you go live, whether each channel gets the landscape stream, the portrait one or both." : "Goes live twice on this channel, once for each layout.") + " This needs twice the upload speed." : "Only the " + root.draft.mode + " layout goes live. Choose \u201cBoth\u201d at the top of this page to stream the two."
                                    }

                                    RowLayout {
                                        visible: card.usesKey && root.websites[card.entry.service] !== undefined
                                        spacing: 8

                                        Caption {
                                            Layout.fillWidth: true
                                            wrapMode: Text.WordWrap
                                            quiet: true
                                            text: root.websites[card.entry.service]?.text ?? ""
                                        }

                                        TextButton {
                                            text: "Open the website"
                                            onClicked: Qt.openUrlExternally(root.websites[card.entry.service].address)
                                        }
                                    }

                                    Field {
                                        Layout.fillWidth: true
                                        visible: card.usesKey && ["custom", "kick", "instagram"].includes(card.entry.service)
                                        text: card.entry.custom_server
                                        placeholderText: card.entry.service === "custom" ? "Server, such as rtmp://example.com/live, srt://example.com:9000 or a WHIP address" : "Server address, which is beside the stream key"
                                        Accessible.name: "Server"
                                        onTextEdited: root.changeDestination(card.index, {
                                            custom_server: text
                                        })
                                    }

                                    Field {
                                        Layout.fillWidth: true
                                        visible: card.usesKey
                                        echoMode: TextInput.Password
                                        readonly property string keyName: {
                                            if (card.entry.service === "restreamwhip") {
                                                return "WHIP stream address";
                                            }
                                            if (card.entry.service !== "custom" || card.entry.custom_server.startsWith("rtmp")) {
                                                return "Stream key";
                                            }
                                            return card.entry.custom_server.startsWith("http") ? "Access token, if the server needs one" : "Stream ID, if the server needs one";
                                        }

                                        // A key only fits the service that it was saved for.
                                        readonly property bool isSaved: Backend.savedKeys.includes(card.entry.id) && Backend.settings.destinations.some(old => old.id === card.entry.id && old.service === card.entry.service)

                                        placeholderText: isSaved ? "Saved. Type here to replace it." : keyName
                                        // The cards are made again when a channel is added.
                                        text: root.keys[card.entry.id] ?? ""
                                        Accessible.name: keyName
                                        onTextEdited: root.keys = Object.assign({}, root.keys, {
                                            [card.entry.id]: text
                                        })
                                    }
                                }
                            }
                        }

                        ServiceTiles {
                            visible: root.shows("Where to stream: add a channel, sign in, stream key, server, service, YouTube, Twitch, Kick, Restream, Facebook, Instagram")
                            Layout.fillWidth: true
                            onChosen: service => root.addDestination(service)
                        }

                        Heading {
                            text: "Advanced"
                        }

                        Row2 {
                            label: "Stream delay"
                            words: "latency late seconds sniping"

                            NumberField {
                                Layout.preferredWidth: Theme.size(90)
                                number: root.draft.delay_seconds
                                minimum: 0
                                maximum: 900
                                Accessible.name: "Stream delay in seconds"
                                onEntered: number => root.change({
                                        delay_seconds: Math.round(number)
                                    })
                            }

                            Caption {
                                Layout.fillWidth: true
                                text: "seconds, 0 for none"
                                quiet: true
                            }
                        }
                    }

                    Part {
                        name: "quality"

                        Repeater {
                            model: root.layouts.filter(layout => root.draft.mode === "both" || root.draft.mode === layout.value)

                            Row2 {
                                id: quality

                                required property var modelData

                                label: modelData.label
                                words: "quality resolution bitrate 1080p 720p 480p"

                                Choice {
                                    options: root.qualities
                                    value: root.draft[quality.modelData.value].quality
                                    Accessible.name: quality.label + " resolution"
                                    onChosen: value => root.changeOutput(quality.modelData.value, {
                                            quality: value
                                        })
                                }

                                NumberField {
                                    Layout.preferredWidth: Theme.size(90)
                                    number: root.draft[quality.modelData.value].bitrate_kbps
                                    minimum: 500
                                    maximum: 51000
                                    Accessible.name: quality.label + " bitrate"
                                    onEntered: number => root.changeOutput(quality.modelData.value, {
                                            bitrate_kbps: Math.round(number)
                                        })
                                }

                                Caption {
                                    Layout.fillWidth: true
                                    text: "kbps"
                                    quiet: true
                                }
                            }
                        }

                        Row2 {
                            label: "Frames per second"
                            words: "fps frame rate quality"

                            Choice {
                                options: [60, 30].map(fps => ({
                                            label: String(fps),
                                            value: fps
                                        }))
                                value: root.draft.fps
                                Accessible.name: "Frames per second"
                                onChosen: value => root.change({
                                        fps: value
                                    })
                            }

                            Item {
                                Layout.fillWidth: true
                            }
                        }

                        Heading {
                            text: "Advanced"
                        }

                        Row2 {
                            label: "Video encoder"
                            words: "hardware nvidia nvenc amd intel quick sync apple x264 processor"

                            Choice {
                                Layout.preferredWidth: Theme.size(220)
                                options: [["Best available", "auto"], ["NVIDIA", "nvenc"], ["AMD", "amf"], ["Intel Quick Sync", "qsv"], ["Apple", "videotoolbox"], ["Processor (x264)", "x264"]].map(([label, value]) => ({
                                            label: label,
                                            value: value
                                        }))
                                value: root.draft.encoder
                                Accessible.name: "Video encoder"
                                onChosen: value => root.change({
                                        encoder: value
                                    })
                            }

                            Item {
                                Layout.fillWidth: true
                            }
                        }

                        Row2 {
                            available: Backend.gpus.length > 1
                            label: "Graphics card"
                            words: "gpu adapter black capture"

                            Choice {
                                Layout.preferredWidth: Theme.size(320)
                                options: Backend.gpus
                                value: Backend.gpu
                                Accessible.name: "Graphics card"
                                onChosen: value => Backend.run("setGpu", {
                                        number: value
                                    })
                            }

                            Caption {
                                Layout.fillWidth: true
                                text: "If the screen capture is black, choose the other one."
                                quiet: true
                                wrapMode: Text.WordWrap
                            }
                        }

                        Check {
                            Layout.fillWidth: true
                            visible: root.shows(text + " low end slow lag performance")
                            text: "Weak computer: less work for each frame, with a slightly softer picture"
                            checked: root.draft.low_end
                            onToggled: root.change({
                                low_end: checked
                            })
                        }

                        Row2 {
                            label: "Audio bitrate"
                            words: "sound quality"

                            NumberField {
                                Layout.preferredWidth: Theme.size(90)
                                number: root.draft.audio_bitrate_kbps
                                minimum: 64
                                maximum: 320
                                Accessible.name: "Audio bitrate"
                                onEntered: number => root.change({
                                        audio_bitrate_kbps: Math.round(number)
                                    })
                            }

                            Caption {
                                Layout.fillWidth: true
                                text: "kbps"
                                quiet: true
                            }
                        }
                    }

                    Part {
                        name: "recording"

                        Row2 {
                            label: "Folder"
                            words: "recording save video files"

                            Caption {
                                Layout.fillWidth: true
                                text: root.draft.recording_folder ?? Backend.recordingFolder
                                elide: Text.ElideMiddle
                            }

                            TextButton {
                                text: "Choose"
                                onClicked: Backend.pick("folder", "", Backend.recordingFolder, value => root.change({
                                        recording_folder: value
                                    }))
                            }
                        }

                        Row2 {
                            label: "Recording quality"
                            words: "video bitrate crf better editing size"

                            Choice {
                                Layout.preferredWidth: Theme.size(220)
                                options: [["Same as the stream", "stream"], ["High", "high"], ["Highest, large files", "highest"]].map(([label, value]) => ({
                                            label: label,
                                            value: value
                                        }))
                                value: root.draft.recording_quality
                                Accessible.name: "Recording quality"
                                onChosen: value => root.change({
                                        recording_quality: value
                                    })
                            }

                            Caption {
                                Layout.fillWidth: true
                                text: root.draft.recording_quality === "stream" ? "" : "Encodes recordings apart from streams, which is more work."
                                quiet: true
                                wrapMode: Text.WordWrap
                            }
                        }

                        Row2 {
                            label: "Replay length"
                            words: "buffer clip instant"

                            NumberField {
                                Layout.preferredWidth: Theme.size(90)
                                number: root.draft.replay_seconds
                                minimum: 0
                                maximum: 600
                                Accessible.name: "Replay length in seconds"
                                onEntered: number => root.change({
                                        replay_seconds: Math.round(number)
                                    })
                            }

                            Caption {
                                Layout.fillWidth: true
                                text: "seconds, 0 for off"
                                quiet: true
                            }
                        }

                        Heading {
                            text: "Advanced"
                        }

                        Row2 {
                            label: "Recording format"
                            words: "codec h264 h265 hevc av1 video"

                            Choice {
                                Layout.preferredWidth: Theme.size(220)
                                options: [["H.264, plays everywhere", "h264"], ["HEVC, smaller files", "hevc"], ["AV1, smallest files", "av1"]].map(([label, value]) => ({
                                            label: label,
                                            value: value
                                        }))
                                value: root.draft.recording_codec
                                Accessible.name: "Recording format"
                                onChosen: value => root.change({
                                        recording_codec: value
                                    })
                            }

                            Caption {
                                Layout.fillWidth: true
                                visible: root.draft.recording_codec !== "h264"
                                text: "Needs a graphics card that can encode it. Otherwise it records H.264."
                                quiet: true
                                wrapMode: Text.WordWrap
                            }
                        }

                        Check {
                            Layout.fillWidth: true
                            visible: root.shows(text + " pause recording video")
                            text: "Encode recordings separately: they can pause while live, but it is more work"
                            checked: root.draft.separate_recording || !enabled
                            // Other pictures than those of the stream need this.
                            enabled: root.draft.recording_quality === "stream" && root.draft.recording_codec === "h264"
                            onToggled: root.change({
                                separate_recording: checked
                            })
                        }

                        Check {
                            Layout.fillWidth: true
                            visible: root.shows(text + " alac audio quality editing recording")
                            text: "Record the sound without loss, for editing: larger files"
                            checked: root.draft.lossless_audio
                            onToggled: root.change({
                                lossless_audio: checked
                            })
                        }

                        Row2 {
                            label: "New recording file"
                            words: "split file size length minutes"

                            NumberField {
                                Layout.preferredWidth: Theme.size(90)
                                number: root.draft.split_minutes
                                minimum: 0
                                maximum: 1440
                                Accessible.name: "Minutes before a new recording file"
                                onEntered: number => root.change({
                                        split_minutes: Math.round(number)
                                    })
                            }

                            Caption {
                                Layout.fillWidth: true
                                text: "minutes after the last one, 0 for one file"
                                quiet: true
                            }
                        }
                    }

                    Part {
                        name: "scenes"

                        Row2 {
                            label: "Move from OBS Studio"
                            words: "import scenes profile"

                            TextButton {
                                text: "Import scenes"
                                help: "Puts the scenes of an OBS collection into the horizontal layout"
                                onClicked: root.leave(() => Backend.importFromObs(() => root.closed()))
                            }

                            TextButton {
                                text: "Import profile"
                                help: "Choose basic.ini in the folder of an OBS profile. Brings its channel, quality and folder"
                                onClicked: root.leave(() => Backend.importProfileFromObs(() => root.closed()))
                            }
                        }

                        Row2 {
                            label: "Move between computers"
                            words: "export import scene collection copy backup"

                            TextButton {
                                text: "Export scenes"
                                help: "Writes this scene collection with both layouts to a file. Pictures and videos stay where they are"
                                onClicked: Backend.exportScenes()
                            }

                            TextButton {
                                text: "Import scenes"
                                help: "Adds a scene collection that was exported"
                                onClicked: root.leave(() => Backend.importScenes(() => root.closed()))
                            }
                        }

                        NamedFiles {
                            visible: root.shows("Scene collection")
                            label: "Scene collection"
                            names: Backend.collections
                            current: Backend.collection
                            kind: "Collection"
                        }

                        NamedFiles {
                            visible: root.shows("Profile")
                            label: "Profile"
                            names: Backend.profiles
                            current: Backend.profile
                            kind: "Profile"
                            // The draft belongs to the profile that was open.
                            onOpened: {
                                root.keys = {};
                                root.draft = root.copy();
                            }
                            waits: true
                            onChangeRequested: then => root.leave(then)
                        }
                    }

                    Part {
                        name: "look"

                        Row2 {
                            label: "Colours"
                            words: "look theme dark light mode"

                            Segments {
                                Layout.preferredWidth: Theme.size(360)
                                options: [["Dark", "dark"], ["Light", "light"], ["Automatic", "system"]].map(([label, value]) => ({
                                            label: label,
                                            value: value
                                        }))
                                value: Backend.look.theme
                                onChosen: value => root.changeLook({
                                        theme: value
                                    })
                            }
                        }

                        Row2 {
                            label: "Text size"
                            words: "look font large small zoom scale"

                            Segments {
                                Layout.preferredWidth: Theme.size(360)
                                options: [100, 125, 150].map(percent => ({
                                            label: percent + "%",
                                            value: percent
                                        }))
                                value: Backend.look.textPercent
                                onChosen: value => root.changeLook({
                                        textPercent: value
                                    })
                            }
                        }
                    }

                    Part {
                        name: "app"

                        Row2 {
                            label: "Version " + Backend.updates.version
                            words: "updates new download"

                            TextButton {
                                text: Backend.updates.newVersion ? "Get version " + Backend.updates.newVersion : "Look for updates"
                                help: "On GitHub"
                                colour: Backend.updates.newVersion ? Theme.accent : Theme.control
                                onClicked: Backend.updates.newVersion ? Backend.openDownloads() : Backend.lookForUpdates()
                            }

                            Caption {
                                visible: text !== ""
                                Layout.fillWidth: true
                                text: Backend.updateCheck
                                quiet: true
                                wrapMode: Text.WordWrap
                            }
                        }

                        Check {
                            Layout.fillWidth: true
                            visible: root.shows(text + " version download internet privacy")
                            text: "Look for updates at each start"
                            checked: Backend.updates.on
                            onToggled: Backend.run("lookForUpdates", {
                                on: checked
                            })
                        }

                        Flow {
                            Layout.fillWidth: true
                            spacing: 8

                            TextButton {
                                visible: root.shows(text + " hotkeys push to talk")
                                text: "Keyboard shortcuts"
                                onClicked: root.leave(root.hotkeysRequested)
                            }

                            TextButton {
                                visible: root.shows(text + " obs safe mode")
                                text: "Plugins"
                                onClicked: root.leave(root.pluginsRequested)
                            }

                            TextButton {
                                visible: root.shows(text + " computer test wizard")
                                text: "Run the first setup again"
                                onClicked: root.leave(root.setupRequested)
                            }

                            TextButton {
                                visible: root.shows(text + " error report problem")
                                text: "Show the log"
                                help: "What the app did, to find or report a problem"
                                onClicked: root.leave(root.logRequested)
                            }
                        }
                    }
                }
            }
        }

        RowLayout {
            Layout.alignment: Qt.AlignRight
            spacing: 8

            TextButton {
                text: "Cancel"
                onClicked: root.leave(root.closed)
            }

            TextButton {
                text: "Save"
                colour: Theme.accent
                onClicked: {
                    // Finishes a field that is still being edited.
                    forceActiveFocus();
                    root.save(root.closed);
                }
            }
        }
    }
}
