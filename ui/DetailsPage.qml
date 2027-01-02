pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

// What the next stream is about, and the scheduled streams (ACC-05 to ACC-07).
Sheet {
    id: root

    property var draft: copy()
    // As the user types it, because the last comma has to stay.
    property string tagText: draft.tags.join(", ")
    property bool isChanged: false
    readonly property var signedIn: Backend.accounts.filter(account => account.account !== null)
    readonly property var websites: Backend.settings.destinations.filter(destination => ["facebook", "instagram"].includes(destination.service))
    readonly property var languages: ["", "en", "hi", "es", "pt", "fr", "de", "it", "nl", "pl", "tr", "ru", "uk", "ar", "bn", "ta", "te", "mr", "id", "ms", "vi", "th", "ja", "ko", "zh"].map(code => ({
                label: code === "" ? "As on Twitch" : Qt.locale(code).nativeLanguageName || code,
                value: code
            }))

    // When a new scheduled stream starts. First tomorrow at this hour.
    property var start: ({
            day: 1,
            hour: new Date().getHours(),
            minute: 0
        })
    readonly property date startsAt: dayFromNow(start.day, start.hour, start.minute)
    readonly property var days: Array.from({
        length: 90
    }, (_, day) => ({
                label: (day === 0 ? "Today, " : day === 1 ? "Tomorrow, " : "") + dayFromNow(day, 12, 0).toLocaleDateString(Qt.locale(), "ddd d MMM"),
                value: day
            }))
    readonly property var hours: Array.from({
        length: 24
    }, (_, hour) => ({
                label: new Date(2000, 0, 1, hour).toLocaleTimeString(Qt.locale(), is12Hours ? "h AP" : "HH"),
                value: hour
            }))
    readonly property var minutes: Array.from({
        length: 12
    }, (_, index) => ({
                label: String(index * 5).padStart(2, "0"),
                value: index * 5
            }))
    readonly property bool is12Hours: Qt.locale().timeFormat(Locale.ShortFormat).toLowerCase().includes("a")
    // What Go Live starts, for each channel that has a scheduled stream.
    readonly property var chosen: Backend.channels.filter(channel => Backend.picked[channel.id]).map(channel => channel.name + ": " + (Backend.picked[channel.id].title || "Without a title"))

    signal settingsRequested

    function dayFromNow(day: int, hour: int, minute: int): date {
        const now = new Date();
        return new Date(now.getFullYear(), now.getMonth(), now.getDate() + day, hour, minute);
    }

    function changeStart(values: var): void {
        start = Object.assign({}, start, values);
    }

    function copy(): var {
        return JSON.parse(JSON.stringify(Backend.details));
    }

    function has(platform: string): bool {
        return signedIn.some(account => account.platform === platform);
    }

    function names(platforms: var): string {
        return signedIn.filter(account => platforms.includes(account.platform)).map(account => account.label).join(", ");
    }

    function change(values: var): void {
        draft = Object.assign({}, draft, values);
        isChanged = true;
    }

    function save(): void {
        if (isChanged) {
            isChanged = false;
            Backend.run("saveDetails", {
                details: draft
            });
        }
    }

    function pick(platform: string, id: string, destination: var): void {
        save();
        Backend.run("pickUpcoming", {
            platform: platform,
            id: id,
            destination: destination
        });
        // The form now has its title.
        draft = copy();
        tagText = draft.tags.join(", ");
    }

    function time(text: var): string {
        return text ? new Date(text).toLocaleString(Qt.locale(), Locale.ShortFormat) : "No time yet";
    }

    title: "Title and schedule"
    bodyWidth: Theme.size(780)

    Component.onCompleted: {
        for (const account of signedIn) {
            // Kick has no schedule that apps can read.
            if (account.platform === "youtube") {
                Backend.run("findCategories", {
                    platform: "youtube",
                    text: ""
                });
            }
            if (account.platform !== "kick") {
                Backend.run("loadUpcoming", {
                    platform: account.platform
                });
            }
        }
        if (has("restream")) {
            Backend.run("loadChannels");
        }
    }
    Component.onDestruction: save()

    component Heading: Caption {
        Layout.topMargin: 8
        font.pixelSize: Theme.large
        font.weight: Font.DemiBold
        Accessible.role: Accessible.Heading
        Accessible.name: text
    }

    // A field, with the platforms that get it.
    component Part: RowLayout {
        id: part

        required property string label
        property var platforms: []
        default property alias content: slot.data

        visible: platforms.some(platform => root.has(platform))
        Layout.fillWidth: true
        spacing: 12

        ColumnLayout {
            Layout.fillWidth: false
            Layout.preferredWidth: Theme.size(180)
            Layout.alignment: Qt.AlignTop
            spacing: 0

            Caption {
                Layout.preferredHeight: Theme.controlHeight
                text: part.label
            }

            Caption {
                Layout.fillWidth: true
                visible: root.signedIn.length > 1
                text: root.names(part.platforms)
                quiet: true
                wrapMode: Text.WordWrap
                font.pixelSize: Theme.small
            }
        }

        ColumnLayout {
            id: slot

            Layout.fillWidth: true
            Layout.alignment: Qt.AlignTop
            spacing: 6
        }
    }

    component CategoryPart: Part {
        id: category

        required property string platform
        required property string field
        readonly property var found: Backend.foundCategories[platform]
        readonly property var current: root.draft[field] ?? null
        property bool isFinding: false

        function find(): void {
            if (words.text.trim() !== "") {
                isFinding = true;
                Backend.run("findCategories", {
                    platform: platform,
                    text: words.text.trim()
                });
            }
        }

        platforms: [platform]

        RowLayout {
            Layout.fillWidth: true
            spacing: 8

            Caption {
                Layout.fillWidth: true
                text: category.current ? category.current.name : "As on the website"
                quiet: !category.current
            }

            IconButton {
                visible: category.current !== null
                iconName: "close"
                help: "Do not change the category"
                onClicked: root.change({
                    [category.field]: null
                })
            }

            Field {
                id: words

                Layout.preferredWidth: Theme.size(200)
                placeholderText: "Find a category"
                Accessible.name: category.label + ": find"
                onAccepted: category.find()
            }

            TextButton {
                text: "Find"
                enabled: words.text.trim() !== ""
                onClicked: category.find()
            }
        }

        Flow {
            Layout.fillWidth: true
            visible: category.isFinding && category.found !== undefined
            spacing: 6

            Repeater {
                model: (category.found?.found ?? []).slice(0, 12)

                TextButton {
                    required property var modelData

                    text: modelData.name
                    onClicked: {
                        root.change({
                            [category.field]: modelData
                        });
                        words.clear();
                        category.isFinding = false;
                    }
                }
            }

            Caption {
                visible: category.found?.found.length === 0
                text: "No category has “" + (category.found?.words ?? "") + "” in its name."
                quiet: true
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
            spacing: 10

            RowLayout {
                visible: root.signedIn.length === 0
                spacing: 12

                Caption {
                    Layout.fillWidth: true
                    wrapMode: Text.WordWrap
                    text: "Sign in to YouTube, Twitch, Kick or Restream to set the title from here and to see your scheduled streams."
                }

                TextButton {
                    text: "Open the settings"
                    onClicked: root.settingsRequested()
                }
            }

            Caption {
                Layout.fillWidth: true
                visible: root.chosen.length > 0
                text: "Go Live starts your scheduled stream on " + root.chosen.join(", ")
                wrapMode: Text.WordWrap
            }

            Part {
                label: "Title"
                platforms: ["youtube", "twitch", "kick", "restream"]

                Field {
                    Layout.fillWidth: true
                    text: root.draft.title
                    maximumLength: 100
                    placeholderText: "An empty field changes nothing there"
                    Accessible.name: "Title"
                    onTextEdited: root.change({
                        title: text
                    })
                }
            }

            Repeater {
                model: root.has("restream") ? Backend.restreamChannels ?? [] : []

                Part {
                    id: channelTitle

                    required property var modelData

                    label: "On " + modelData.name
                    platforms: ["restream"]

                    Field {
                        Layout.fillWidth: true
                        text: root.draft.restream_titles[channelTitle.modelData.id] ?? ""
                        maximumLength: 100
                        placeholderText: "The title above"
                        Accessible.name: "Title " + channelTitle.label
                        onTextEdited: root.change({
                            restream_titles: Object.assign({}, root.draft.restream_titles, {
                                [channelTitle.modelData.id]: text
                            })
                        })
                    }
                }
            }

            Part {
                label: "Description"
                platforms: ["youtube", "restream"]

                TextArea {
                    Layout.fillWidth: true
                    Layout.minimumHeight: Theme.size(80)
                    text: root.draft.description
                    wrapMode: TextEdit.Wrap
                    color: Theme.text
                    font.pixelSize: Theme.normal
                    selectByMouse: true
                    KeyNavigation.priority: KeyNavigation.BeforeItem
                    KeyNavigation.tab: tags
                    Accessible.name: "Description"
                    // It has no signal for only what the user types.
                    onTextChanged: {
                        if (activeFocus && text !== root.draft.description) {
                            root.change({
                                description: text
                            });
                        }
                    }

                    background: Rectangle {
                        radius: Theme.radius
                        color: Theme.window
                        border.width: parent.activeFocus ? 2 : 1
                        border.color: parent.activeFocus ? Theme.accent : Theme.edge
                    }
                }
            }

            Part {
                id: youtubeCategory

                readonly property var chosen: root.draft.youtube_category
                // The saved one shows also before the list is here.
                readonly property var found: Backend.foundCategories.youtube?.found ?? (chosen ? [chosen] : [])
                readonly property var streams: Backend.channels.filter(channel => channel.service === "youtube" && channel.account && Backend.picked[channel.id])

                function openStudio(channel: var): void {
                    Qt.openUrlExternally("https://studio.youtube.com/video/" + encodeURIComponent(Backend.picked[channel.id].id) + "/edit");
                }

                label: "YouTube category"
                platforms: ["youtube"]

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 8

                    Choice {
                        Layout.fillWidth: true
                        options: [
                            {
                                label: "As on the website",
                                value: null
                            }
                        ].concat(youtubeCategory.found.map(category => ({
                                    label: category.name,
                                    value: category.id
                                })))
                        value: youtubeCategory.chosen?.id ?? null
                        Accessible.name: "YouTube category"
                        onChosen: value => root.change({
                                youtube_category: youtubeCategory.found.find(category => category.id === value) ?? null
                            })
                    }

                    TextButton {
                        visible: youtubeCategory.streams.length > 0
                        text: "Choose the game"
                        help: "Opens this stream in YouTube Studio"
                        onClicked: {
                            const streams = youtubeCategory.streams;
                            if (streams.length === 1) {
                                youtubeCategory.openStudio(streams[0]);
                            } else {
                                Backend.openMenu(streams.map(channel => ({
                                            text: channel.name + " (" + channel.layout + ")",
                                            run: () => youtubeCategory.openStudio(channel)
                                        })));
                            }
                        }
                    }
                }

                Caption {
                    Layout.fillWidth: true
                    wrapMode: Text.WordWrap
                    quiet: true
                    font.pixelSize: Theme.small
                    text: "Apps can only set the category on YouTube, not the game. " + (youtubeCategory.streams.length > 0 ? "Choose the game on its website." : "To choose the game, pick a scheduled stream above first.")
                }
            }

            CategoryPart {
                label: "Twitch category"
                platform: "twitch"
                field: "twitch_category"
            }

            CategoryPart {
                label: "Kick category"
                platform: "kick"
                field: "kick_category"
            }

            Part {
                label: "Tags"
                platforms: ["twitch", "kick"]

                Field {
                    id: tags

                    Layout.fillWidth: true
                    text: root.tagText
                    placeholderText: "Up to 10, with commas between them"
                    Accessible.name: "Tags"
                    onTextEdited: {
                        root.tagText = text;
                        root.change({
                            tags: text.split(",").map(tag => tag.trim()).filter(tag => tag !== "")
                        });
                    }
                }
            }

            Part {
                label: "Language"
                platforms: ["twitch"]

                Choice {
                    options: root.languages
                    value: root.draft.language
                    Accessible.name: "Language"
                    onChosen: value => root.change({
                            language: value
                        })
                }
            }

            Part {
                label: "Thumbnail"
                platforms: ["youtube"]

                RowLayout {
                    spacing: 8

                    Image {
                        Layout.preferredWidth: Theme.size(88)
                        Layout.preferredHeight: Theme.size(50)
                        visible: status === Image.Ready
                        source: root.draft.picture ? Backend.fileUrl(root.draft.picture) : ""
                        sourceSize.width: 176
                        fillMode: Image.PreserveAspectCrop
                        asynchronous: true
                    }

                    TextButton {
                        text: root.draft.picture ? "Change" : "Choose a thumbnail"
                        help: "JPEG or PNG, up to 2 MB. 1280x720 looks best."
                        onClicked: Backend.pick("open", "Pictures (*.jpg *.jpeg *.png)", root.draft.picture ?? "", file => root.change({
                                picture: file
                            }))
                    }

                    TextButton {
                        visible: root.draft.picture !== null
                        text: "Remove"
                        onClicked: root.change({
                            picture: null
                        })
                    }
                }
            }

            Part {
                label: "Who can watch"
                platforms: ["youtube"]

                Segments {
                    Layout.preferredWidth: Theme.size(320)
                    options: [
                        {
                            label: "Everyone",
                            value: "public"
                        },
                        {
                            label: "With the link",
                            value: "unlisted"
                        },
                        {
                            label: "Only me",
                            value: "private"
                        }
                    ]
                    value: root.draft.privacy
                    onChosen: value => root.change({
                            privacy: value
                        })
                }

                Check {
                    text: "Made for children"
                    checked: root.draft.made_for_children
                    onToggled: root.change({
                        made_for_children: checked
                    })
                }
            }

            RowLayout {
                visible: root.signedIn.length > 0
                spacing: 12

                TextButton {
                    text: "Send now"
                    help: "Without this, Go Live sends it"
                    colour: Theme.accent
                    enabled: !Object.values(Backend.sentDetails).some(sent => sent.state === "waiting")
                    onClicked: {
                        root.save();
                        Backend.run("sendDetails");
                    }
                }

                Caption {
                    Layout.fillWidth: true
                    quiet: true
                    wrapMode: Text.WordWrap
                    text: "Go Live sends your changes by itself." + (root.has("youtube") ? " A stream that is not scheduled gets them on YouTube when it starts." : "")
                }
            }

            Repeater {
                model: root.signedIn.filter(account => Backend.sentDetails[account.platform] !== undefined)

                RowLayout {
                    id: answer

                    required property var modelData
                    readonly property var sent: Backend.sentDetails[modelData.platform]

                    spacing: 8

                    ServiceIcon {
                        service: answer.modelData.platform
                    }

                    Caption {
                        Layout.fillWidth: true
                        wrapMode: Text.WordWrap
                        color: answer.sent?.state === "problem" ? Theme.warning : Theme.text
                        text: ({
                                waiting: "Sending to " + answer.modelData.label,
                                done: answer.modelData.label + " has it.",
                                problem: answer.sent?.problem ?? ""
                            })[answer.sent?.state] ?? ""
                    }
                }
            }

            Repeater {
                model: root.websites

                RowLayout {
                    id: website

                    required property var modelData
                    readonly property bool isFacebook: modelData.service === "facebook"

                    spacing: 8

                    ServiceIcon {
                        service: website.modelData.service
                    }

                    Caption {
                        Layout.fillWidth: true
                        text: "Set the title and the description on the website of " + (website.isFacebook ? "Facebook." : "Instagram.")
                    }

                    TextButton {
                        text: "Open the website"
                        onClicked: Qt.openUrlExternally(website.isFacebook ? "https://www.facebook.com/live/producer" : "https://www.instagram.com/")
                    }
                }
            }

            Heading {
                visible: root.has("youtube")
                text: "Schedule this stream"
            }

            Flow {
                visible: root.has("youtube")
                Layout.fillWidth: true
                spacing: 8

                Caption {
                    height: Theme.controlHeight
                    text: "Start on YouTube at"
                }

                Choice {
                    width: Theme.size(190)
                    options: root.days
                    value: root.start.day
                    Accessible.name: "Day"
                    onChosen: value => root.changeStart({
                            day: value
                        })
                }

                Choice {
                    width: Theme.size(95)
                    options: root.hours
                    value: root.start.hour
                    Accessible.name: "Hour"
                    onChosen: value => root.changeStart({
                            hour: value
                        })
                }

                Choice {
                    width: Theme.size(75)
                    options: root.minutes
                    value: root.start.minute
                    Accessible.name: "Minute"
                    onChosen: value => root.changeStart({
                            minute: value
                        })
                }

                TextButton {
                    text: Backend.isScheduling ? "Scheduling" : "Schedule"
                    enabled: !Backend.isScheduling && root.startsAt > new Date() && root.draft.title.trim() !== ""
                    help: "Needs a title and a time in the future"
                    onClicked: {
                        root.save();
                        Backend.run("scheduleStream", {
                            time: root.startsAt.toISOString()
                        });
                    }
                }
            }

            Repeater {
                model: ["youtube", "restream", "twitch"].filter(platform => root.has(platform))

                ColumnLayout {
                    id: schedule

                    required property string modelData
                    readonly property var account: Backend.accounts.find(account => account.platform === modelData)
                    readonly property var state: Backend.schedules[modelData]
                    readonly property var entries: state?.entries ?? []
                    // Restream takes both layouts for one entry, YouTube has one for each.
                    readonly property var channels: (modelData === "restream" ? Backend.settings.destinations : Backend.channels).filter(destination => destination.service === modelData)
                    // Without one that uses the account, picking changes one that
                    // has a stream key, or adds a channel.
                    readonly property var destinations: channels.some(channel => channel.account) ? channels.filter(channel => channel.account) : channels

                    function use(entry: var, picked: var): void {
                        if (picked) {
                            Backend.run("unpickUpcoming", {
                                destination: picked.id
                            });
                        } else if (destinations.length < 2 || modelData === "twitch") {
                            root.pick(modelData, entry.id, modelData === "twitch" ? null : destinations[0]?.id ?? null);
                        } else {
                            Backend.openMenu(destinations.map(destination => ({
                                        text: destination.name + " (" + destination.layout + ")",
                                        run: () => root.pick(modelData, entry.id, destination.id)
                                    })));
                        }
                    }

                    Layout.fillWidth: true
                    spacing: 6

                    RowLayout {
                        spacing: 8

                        ServiceIcon {
                            service: schedule.modelData
                        }

                        Heading {
                            Layout.fillWidth: true
                            Layout.topMargin: 0
                            text: "Scheduled on " + schedule.account.label
                        }

                        TextButton {
                            text: schedule.state?.isLoading ? "Looking" : "Refresh"
                            enabled: !schedule.state?.isLoading
                            Accessible.name: "Refresh the streams on " + schedule.account.label
                            onClicked: Backend.run("loadUpcoming", {
                                platform: schedule.modelData
                            })
                        }
                    }

                    Caption {
                        Layout.fillWidth: true
                        wrapMode: Text.WordWrap
                        visible: text !== ""
                        quiet: !schedule.state?.problem
                        color: schedule.state?.problem ? Theme.warning : Theme.quiet
                        text: {
                            if (schedule.state?.problem) {
                                return schedule.state.problem;
                            }
                            if (schedule.state?.entries && schedule.entries.length === 0) {
                                return "Nothing is scheduled on " + schedule.account.label + ".";
                            }
                            if (schedule.entries.length === 0) {
                                return "";
                            }
                            if (schedule.modelData === "twitch") {
                                return "Picking one fills in its title and category above.";
                            }
                            const change = schedule.channels.length > 0 && schedule.channels.every(channel => !channel.account) ? " Your channel then uses your account instead of its stream key." : "";
                            const isBoth = schedule.modelData === "youtube" && schedule.channels.length > 1 && Backend.settings.destinations.some(channel => channel.second_id && channel.service === schedule.modelData);
                            const both = isBoth ? " Each layout can have its own. One without gets a new stream with the title above." : "";
                            return "Pick the one that Go Live starts." + change + both;
                        }
                    }

                    Repeater {
                        model: schedule.entries

                        Rectangle {
                            id: row

                            required property var modelData
                            readonly property var picked: schedule.destinations.find(destination => Backend.picked[destination.id]?.id === modelData.id)

                            Layout.fillWidth: true
                            implicitHeight: Theme.size(66)
                            radius: Theme.radius
                            color: Theme.panel
                            border.width: picked ? 2 : 0
                            border.color: Theme.accent

                            MouseArea {
                                anchors.fill: parent
                                // Only the button takes it back, so that a double
                                // click does not.
                                enabled: !row.picked
                                cursorShape: Qt.PointingHandCursor
                                onClicked: schedule.use(row.modelData, null)
                            }

                            RowLayout {
                                anchors.fill: parent
                                anchors.margins: 8
                                spacing: 12

                                Rectangle {
                                    Layout.preferredWidth: Theme.size(88)
                                    Layout.fillHeight: true
                                    visible: schedule.modelData !== "twitch"
                                    color: Theme.control

                                    Image {
                                        anchors.fill: parent
                                        source: row.modelData.picture ?? ""
                                        fillMode: Image.PreserveAspectCrop
                                        asynchronous: true
                                    }
                                }

                                ColumnLayout {
                                    Layout.fillWidth: true
                                    spacing: 2

                                    Caption {
                                        Layout.fillWidth: true
                                        text: row.modelData.title || "Without a title"
                                        font.weight: Font.Medium
                                    }

                                    Caption {
                                        Layout.fillWidth: true
                                        quiet: true
                                        text: root.time(row.modelData.time) + (row.modelData.category ? ", " + row.modelData.category.name : "") + (row.picked ? ". Go Live starts it on " + row.picked.name + " (" + (schedule.modelData === "restream" && row.picked.second_id ? "both layouts" : row.picked.layout) + ")." : "")
                                    }
                                }

                                TextButton {
                                    text: row.picked ? "Do not use" : schedule.modelData === "twitch" ? "Use its title" : "Pick"
                                    Accessible.name: text + ": " + row.modelData.title
                                    onClicked: schedule.use(row.modelData, row.picked)
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
