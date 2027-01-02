pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Templates as T
import QtTest
import ".."
import "state.js" as State

// Uses everything that a user can click or type in, on every page, and checks
// that it does something. `scripts/test-ui.sh` also checks that the app
// understands each command that this sends.
TestCase {
    id: test

    property var commands: []
    // Every command, as it was sent.
    property var sent: ({})
    property var menu: null
    // The kinds of system dialogs that were asked for.
    property var picks: []
    property size room: Qt.size(1280, 800)
    // What the user picks in them.
    readonly property var choices: ({
            open: "/home/streamer/a.json",
            save: "/home/streamer/b.json",
            folder: "/home/streamer",
            colour: "#80112233",
            font: {
                face: "Arial",
                size: 20,
                style: "Bold",
                bold: true,
                italic: false
            }
        })
    readonly property var sections: ["quality", "recording", "scenes", "look", "app"].map(section => "settings " + section)
    readonly property var pages: ["palette", "source", "sound", "details", "outputs", "settings", "hotkeys", "plugins", "log", "performance", "pages"]
    readonly property Main main: window.item as Main
    // These open the browser or the file manager, or are already as they are.
    readonly property var quiet: ["Open the website", "Choose the game", "Show me how", "Get version 0.2.0", "Open the folder", "Open the recordings", "Open the plugin folder", "Open the browser again", "Export scenes", "Copy all", "Version 0.2.0 is available"]
    // A button for the page that is already open.
    readonly property var here: ({
            "Settings": "settings",
            "Title and schedule": "details",
            "Streams and recordings": "outputs"
        })

    readonly property var live: ({
            outputs: [
                {
                    kind: "stream",
                    destination: 1,
                    layout: null,
                    name: "My server",
                    state: "running",
                    seconds: 5,
                    kbps: 6000,
                    dropped: 0,
                    frames: 100
                },
                {
                    kind: "recording",
                    destination: null,
                    layout: "horizontal",
                    name: "Recording (horizontal)",
                    state: "running",
                    seconds: 5,
                    kbps: 6000,
                    dropped: 0,
                    frames: 100
                },
                {
                    kind: "replay",
                    destination: null,
                    layout: "horizontal",
                    name: "Replay (horizontal)",
                    state: "running",
                    seconds: 5,
                    kbps: 6000,
                    dropped: 0,
                    frames: 100
                },
                {
                    kind: "camera",
                    destination: null,
                    layout: "vertical",
                    name: "Virtual camera (vertical)",
                    state: "running",
                    seconds: 5,
                    kbps: 0,
                    dropped: 0,
                    frames: 100
                }
            ],
            studio: {
                onAir: 11,
                name: "Pause",
                changed: true,
                view: "beside"
            },
            transition: Object.assign({}, State.idle.transition, {
                hasForm: true
            }),
            layout: "vertical",
            message: null
        })
    readonly property var states: ({
            idle: {},
            live: live,
            signedOut: {
                accounts: State.idle.accounts.map(account => Object.assign({}, account, {
                        account: null
                    }))
            },
            signingIn: {
                accounts: State.idle.accounts.map(account => Object.assign({}, account, {
                        account: null,
                        isSigningIn: true,
                        code: "ABCD"
                    }))
            },
            filter: {
                form: Object.assign({}, State.idle.form, {
                    filter: 60
                })
            },
            group: {
                selected: Object.assign({}, State.idle.selected, {
                    id: 50,
                    isGroup: true,
                    source: null,
                    name: "Group"
                }),
                about: null,
                form: null
            },
            compact: {
                compact: true
            },
            empty: {
                items: [],
                groups: [],
                places: [],
                selected: null,
                about: null,
                form: null,
                layout: "vertical",
                verticalEmpty: true
            }
        })

    function sheet(): Sheet {
        return find(main, item => item instanceof Sheet, [])[0] as Sheet;
    }

    // Presses the button with this text or name.
    function press(name: string): void {
        settle();
        const button = find(main, item => isButton(item) && described(item) === name, [])[0];
        verify(button, name);
        reveal(button);
        mouseClick(button);
        settle();
    }

    function write(name: string, text: string): void {
        settle();
        const field = find(main, item => item instanceof T.TextField && described(item) === name, [])[0];
        verify(field, name);
        reveal(field);
        mouseClick(field);
        field.selectAll();
        for (const letter of text) {
            keyClick(letter);
        }
    }

    function last(name: string): var {
        const found = commands.filter(command => command.do === name);
        verify(found.length > 0, name + " in " + commands.map(command => command.do).join());
        return found[found.length - 1];
    }

    // What the app would show now.
    function show(name: string): void {
        Backend.receive(JSON.stringify(Object.assign({}, State.idle, states[name])));
    }

    function restart(name: string, wanted: string): void {
        const [page, more] = wanted.split(" ");
        window.active = false;
        show(name);
        window.active = true;
        if (page === "place") {
            (find(main, item => item instanceof Inspector, [])[0] as Inspector).tab = "place";
        } else if (page === "setup") {
            Backend.receive('{"setupDone": false}');
            Backend.started = false;
            Backend.start();
            (sheet() as SetupPage).step = Number(more ?? 0);
        } else if (page !== "") {
            main.open(page);
            verify(main.page !== null, page);
            if (more) {
                sheet().section = more;
            }
        }
        settle();
    }

    // Everything on the screen, except the buttons over a popup.
    function find(parent: Item, wanted: var, found: var): var {
        for (const child of parent.children) {
            if (child.visible && child.enabled && child.width > 0) {
                if (wanted(child)) {
                    found.push(child);
                }
                find(child, wanted, found);
            }
        }
        return found;
    }

    function described(item: Item): string {
        return item.Accessible.name || item.text || item.toString();
    }

    function onScreen(): string {
        const parts = [];
        find(main, item => {
            parts.push([item.text, item.checked, item.currentIndex, item.isCurrent, item.x, item.y].join("|"));
            return false;
        }, []);
        return parts.join("\n");
    }

    function effects(): string {
        return [commands.length, picks.length, menu !== null, main.page, JSON.stringify(sheet()?.draft)].join() + onScreen();
    }

    // Brings an item into the visible part of its list or page.
    function reveal(item: Item): void {
        for (let parent = item.parent; parent; parent = parent.parent) {
            if (parent instanceof Flickable) {
                const view = parent as Flickable;
                const place = item.mapToItem(view.contentItem, 0, item.height / 2).y;
                const most = Math.max(0, view.contentHeight - view.height);
                view.contentY = Math.min(most, Math.max(0, place - view.height / 2)) + view.originY;
            }
        }
        settle();
    }

    function scrolls(item: Item): bool {
        for (let parent = item.parent; parent; parent = parent.parent) {
            if (parent instanceof Flickable) {
                return true;
            }
        }
        return false;
    }

    // Until everything has its place.
    function settle(): void {
        wait(0);
        while (isPolishScheduled(test.Window.window)) {
            waitForPolish(test.Window.window);
            wait(0);
        }
    }

    function forget(): void {
        commands = [];
        menu = null;
        picks = [];
    }

    // Answers yes, if the app asks something.
    function agree(place: string): void {
        settle();
        const question = find(main, item => item instanceof Question, [])[0] as Question;
        if (question) {
            const before = commands.length;
            const action = question.action;
            mouseClick(find(question, item => item instanceof TextButton && item.text === action, [])[0]);
            verify(commands.length > before, place + ": " + action);
            compare(main.question, null);
        }
    }

    // Chooses each entry of a menu.
    function useMenu(place: string): void {
        const numbers = [];
        const collect = rows => {
            for (const row of rows) {
                if (row?.rows) {
                    collect(row.rows);
                } else if (row && row.enabled !== false) {
                    numbers.push([row.number, row.text]);
                }
            }
        };
        collect(menu);
        verify(numbers.length > 0, place);
        const chosen = Backend.whenPicked;
        for (const [number, text] of numbers) {
            Backend.whenPicked = chosen;
            const before = effects();
            Backend.finishPick(number);
            verify(effects() !== before, place + ", menu: " + text);
            agree(place + ", menu: " + text);
        }
        menu = null;
    }

    // Does the same to each item of a kind.
    function useAll(state: string, page: string, wanted: var, use: var): void {
        restart(state, page);
        const count = find(main, wanted, []).length;
        for (let index = 0; index < count; index++) {
            // What was used can have changed the page.
            if (index > 0) {
                restart(state, page);
            }
            // Lists make their rows a little later.
            tryVerify(() => find(main, wanted, []).length > index);
            const item = find(main, wanted, [])[index];
            const place = [state, page || "main window", described(item)].join(", ");
            reveal(item);
            forget();
            const before = effects();
            if (use(item, place) === false) {
                continue;
            }
            const isQuiet = quiet.includes(item.text) || item.isCurrent === true || (page !== "" && here[described(item)] === page.split(" ")[0]);
            verify(isQuiet || effects() !== before, "nothing happened: " + place);
            if (menu) {
                useMenu(place);
            }
            for (const mode of picks.splice(0)) {
                const now = effects();
                Backend.finishPick(choices[mode]);
                verify(effects() !== now || commands.length > 0, place + ", " + mode);
            }
            agree(place);
        }
    }

    function click(item: Item, place: string): void {
        // The status bar has other buttons in it, but not at its end.
        const x = item instanceof StatusBar ? item.width - 10 : item.width / 2;
        const middle = item.mapToItem(main, x, item.height / 2);
        verify(middle.x > 0 && middle.y > 0 && middle.x < main.width && middle.y < main.height, "outside: " + place);
        mouseClick(item, x, item.height / 2);
    }

    function isButton(item: Item): bool {
        return item instanceof T.AbstractButton && !(item instanceof T.ComboBox) && !(item.parent instanceof T.ComboBox);
    }

    function test_buttons_data(): var {
        const rows = [];
        for (const state of ["idle", "live"]) {
            for (const page of ["", "place", ...pages, ...sections]) {
                rows.push([state, page]);
            }
        }
        rows.push(["signedOut", "settings"], ["signingIn", "settings"], ["signedOut", "details"], ["filter", ""], ["group", ""], ["compact", ""], ["empty", ""], ["idle", "setup"], ["idle", "setup 1"], ["idle", "setup 2"], ["idle", "setup 3"]);
        return rows.map(([state, page]) => ({
                    tag: state + ", " + (page || "main window"),
                    state: state,
                    page: page
                }));
    }

    function test_buttons(row: var): void {
        useAll(row.state, row.page, isButton, click);
    }

    function test_everything_fits_data(): var {
        const rows = [];
        for (const [width, height, isCompact] of [[1280, 720, false], [800, 560, false], [480, 400, true]]) {
            for (const textPercent of [100, 125, 150]) {
                rows.push({
                    tag: `${width} x ${height}, text ${textPercent}%`,
                    size: Qt.size(width, height),
                    isCompact: isCompact,
                    textPercent: textPercent
                });
            }
        }
        return rows;
    }

    // At the smallest window that the app allows, no button may be cut off.
    function test_everything_fits(row: var): void {
        const problems = [];
        room = row.size;
        for (const state of ["idle", "live"]) {
            for (const page of row.isCompact ? [""] : ["", "place", ...pages, ...sections, "setup", "setup 1", "setup 2", "setup 3"]) {
                restart(state, page);
                Backend.receive(JSON.stringify({
                    compact: row.isCompact,
                    look: Object.assign({}, State.idle.look, {
                        textPercent: row.textPercent
                    })
                }));
                settle();
                for (const item of find(main, isButton, [])) {
                    const from = item.mapToItem(main, 0, 0);
                    const to = item.mapToItem(main, item.width, item.height);
                    const isCut = from.x < -1 || to.x > main.width + 1 || !(item instanceof T.CheckBox) && item.implicitWidth > item.width + 1 || !scrolls(item) && to.y > main.height + 1;
                    if (isCut) {
                        problems.push(`${state} ${page || "main"}: ${described(item)} from ${from.x} to ${to.x}, wants ${item.implicitWidth}, bottom ${to.y}`);
                    }
                }
            }
        }
        compare(problems.join("\n"), "");
    }

    function test_choices(): void {
        for (const page of ["", "place", "settings", ...sections, "details", "pages"]) {
            useAll("idle", page, item => item instanceof Choice, (item, place) => {
                const other = item.options.findIndex((_, index) => index !== item.currentIndex);
                verify(other >= 0, place);
                item.currentIndex = other;
                item.activated(other);
            });
        }
    }

    function test_fields(): void {
        for (const page of ["", "place", "settings", ...sections, "details", "pages", "palette"]) {
            useAll("idle", page, item => item instanceof T.TextField, (item, place) => {
                mouseClick(item);
                verify(item.activeFocus, place);
                item.selectAll();
                const text = item.text;
                keyClick(Qt.Key_7);
                keyClick(Qt.Key_7);
                keyClick(Qt.Key_Return);
                verify(item.text !== text || commands.length > 0, place);
            });
        }
    }

    function test_sliders(): void {
        useAll("idle", "", item => item instanceof T.Slider, item => mouseClick(item, 12, item.height / 2));
    }

    function test_right_clicks(): void {
        useAll("idle", "", item => item instanceof ListRow, (item, place) => {
            mouseClick(item, item.width / 2, item.height / 2, Qt.RightButton);
            verify(menu, place);
        });
        forget();
        Backend.openPreviewMenu();
        useMenu("preview");
        Backend.receive('{"selected": null}');
        Backend.openPreviewMenu();
        useMenu("empty preview");
    }

    function test_double_clicks(): void {
        useAll("idle", "", item => item instanceof ListRow, (item, place) => {
            mouseDoubleClickSequence(item);
            const field = find(item, other => other instanceof T.TextField, [])[0];
            verify(field, place);
            const old = field.text;
            verify(!old.includes("("), old);
            forget();
            keyClick(Qt.Key_End);
            keyClick(Qt.Key_7);
            keyClick(Qt.Key_Return);
            compare(commands.length, 1, place);
            compare(commands[0].name, old + "7");
        });
    }

    function test_settings_are_saved(): void {
        restart("idle", "settings");
        write("Name", "Mine");
        write("Server", "rtmp://localhost/x");
        write("Stream key", "test");
        press("Quality");
        write("Horizontal bitrate", "4500");
        press("Stream");
        press("Remove Kick and its stream key");
        press("Add Twitch");
        press("Save");
        const {
            settings,
            keys
        } = last("saveSettings");
        compare(settings.destinations[0].name, "Mine");
        compare(settings.destinations[0].custom_server, "rtmp://localhost/x");
        compare(settings.horizontal.bitrate_kbps, 4500);
        verify(!settings.destinations.some(destination => destination.name === "Kick"));
        compare(settings.destinations[settings.destinations.length - 1].service, "twitch");
        compare(keys, [[1, "test"]]);
        compare(main.page, null);
    }

    function test_unsaved_settings_data(): var {
        return ["Cancel", "Close", "Escape", "Keyboard shortcuts", "Plugins", "Show the log", "Run the first setup again"].map(way => ({
                    tag: way
                }));
    }

    // Nothing that the user typed may go without a question.
    function test_unsaved_settings(row: var): void {
        const leave = () => {
            if (row.tag === "Escape") {
                keyClick(Qt.Key_Escape);
            } else {
                if (!["Cancel", "Close"].includes(row.tag)) {
                    press("App");
                }
                press(row.tag);
            }
        };
        restart("idle", "settings");
        leave();
        verify(!(sheet() instanceof SettingsPage), "nothing to ask");

        for (const [name, text] of [["Stream key", "test"], ["Horizontal bitrate", "4500"]]) {
            restart("idle", "settings");
            if (name !== "Stream key") {
                press("Quality");
            }
            write(name, text);
            forget();
            leave();
            verify(sheet() instanceof SettingsPage);
            press("Keep editing");
            compare(commands.length, 0);
            leave();
            press("Save changes");
            const saved = last("saveSettings");
            compare(name === "Stream key" ? saved.keys[0][1] : String(saved.settings.horizontal.bitrate_kbps), text);
            verify(!(sheet() instanceof SettingsPage));
        }

        restart("idle", "settings");
        write("Stream key", "test");
        forget();
        leave();
        press("Do not save");
        verify(!commands.some(command => command.do === "saveSettings"));
        verify(!(sheet() instanceof SettingsPage));
    }

    // What is edited is left of the same layout on air (VID-04).
    function test_studio_side_by_side(): void {
        const slots = () => {
            settle();
            return find(main, item => item instanceof PreviewSlot, []).map(slot => slot as PreviewSlot).sort((a, b) => a.x - b.x);
        };
        restart("idle", "");
        for (const layout of ["horizontal", "vertical"]) {
            Backend.receive(JSON.stringify({
                layout: layout,
                studio: {
                    onAir: 11,
                    name: "Pause",
                    changed: true,
                    view: "beside"
                }
            }));
            const [edited, air] = slots();
            verify(edited.isEdited && air.isMirror);
            compare([edited.layoutName, air.layoutName], [layout, layout]);
            compare(edited.width, air.width);
            verify(edited.x + edited.width <= air.x);
        }
        press("Edited");
        compare(last("viewStudio").view, "edited");
        Backend.receive(JSON.stringify({
            studio: {
                onAir: 11,
                name: "Pause",
                changed: true,
                view: "edited"
            }
        }));
        compare(slots().map(slot => slot.layoutName), ["horizontal", "vertical"]);
        room = Qt.size(480, 400);
        Backend.receive(JSON.stringify({
            compact: true,
            studio: {
                onAir: 11,
                name: "Pause",
                changed: true,
                view: "beside"
            }
        }));
        compare(slots().length, 1);
        verify(slots()[0].isEdited);
    }

    // Drags a row of a list to another place (EDT-11).
    function test_drag_rows(): void {
        const drag = (name, rows) => {
            const row = find(main, item => item instanceof ListRow && described(item).startsWith(name), [])[0];
            verify(row, name);
            forget();
            mouseDrag(row, row.width / 2, row.height / 2, 0, rows * 1.1 * row.height, Qt.LeftButton, Qt.NoModifier, 10);
            settle();
        };
        restart("idle", "");
        Backend.receive(JSON.stringify({
            scenes: State.idle.scenes.concat([
                {
                    id: 12,
                    name: "End"
                }
            ])
        }));
        settle();
        const [first, second, third] = Backend.scenes;
        drag(first.name, 2);
        compare(JSON.parse(JSON.stringify(last("placeScene"))), {
            do: "placeScene",
            scene: first.id,
            index: 2
        });
        drag(third.name, -2);
        compare(last("placeScene").index, 0);
        drag(second.name, -9);
        compare(last("placeScene").index, 0);

        const [top, under, next] = Backend.items;
        drag(top.name, 1);
        compare(JSON.parse(JSON.stringify(last("placeBeside"))), {
            do: "placeBeside",
            item: top.id,
            other: under.id,
            inFront: false
        });
        drag(next.name, -2);
        compare(JSON.parse(JSON.stringify(last("placeBeside"))), {
            do: "placeBeside",
            item: next.id,
            other: top.id,
            inFront: true
        });
    }

    // The top bar stays usable while a page is open.
    function test_other_page_asks_first(): void {
        for (const button of ["Title and schedule", "Streams and recordings"]) {
            restart("idle", "settings");
            write("Stream key", "test");
            press(button);
            verify(sheet() instanceof SettingsPage);
            press("Do not save");
            verify(!(sheet() instanceof SettingsPage));
        }
    }

    // The question leaves the previews and an open page as they are.
    function test_question(): void {
        for (const page of ["", "settings"]) {
            restart("live", page);
            if (page) {
                write("Stream key", "test");
            }
            const open = main.page;
            for (const way of ["Cancel", "Escape", "Enter"]) {
                forget();
                press("End stream");
                verify(main.question, way);
                if (way === "Cancel") {
                    press("Cancel");
                } else {
                    keyClick(way === "Escape" ? Qt.Key_Escape : Qt.Key_Return);
                }
                compare(main.question, null, way);
                compare(commands.length, 0, way);
                compare(main.page, open);
            }
            press("End stream");
            agree("end");
            compare(commands.map(command => command.do), ["endLive"]);
            if (page) {
                compare(sheet().keys[1], "test");
            }
        }
    }

    // Two actions with the same keys both happen.
    function test_shortcut_used_twice(): void {
        restart("idle", "hotkeys");
        const note = "Also used for";
        verify(!onScreen().includes(note));
        Backend.receive(JSON.stringify({
            hotkeys: State.idle.hotkeys.map((row, index) => index === 1 ? Object.assign({}, row, {
                    keys: State.idle.hotkeys[0].keys
                }) : row)
        }));
        settle();
        verify(onScreen().includes(note + " \u201cEnd the stream\u201d"));
        verify(onScreen().includes(note + " \u201cGo live\u201d"));
    }

    // Another profile has other settings, so what is typed here would go.
    function test_another_profile_asks_first(): void {
        const choose = () => {
            press("Scenes and profile");
            const choice = find(main, item => item instanceof Choice && described(item) === "Profile", [])[0] as Choice;
            const other = Backend.profiles.findIndex(name => name !== Backend.profile);
            choice.currentIndex = other;
            choice.activated(other);
        };
        restart("idle", "settings");
        write("Stream key", "test");
        forget();
        choose();
        compare(commands.length, 0);
        press("Keep editing");
        compare(sheet().keys[1], "test");
        choose();
        press("Do not save");
        compare(commands.map(command => command.do), ["openProfile"]);
    }

    // A search looks through all sections (UI-04).
    function test_settings_search(): void {
        restart("idle", "settings");
        const shows = text => find(main, item => item.text === text, []).length > 0;
        for (const [words, label] of [["encoder", "Video encoder"], ["obs", "Move from OBS Studio"], ["dark", "Colours"], ["hotkeys", "Keyboard shortcuts"]]) {
            verify(!shows(label), label);
            write("Search the settings", words);
            settle();
            verify(shows(label), label);
            write("Search the settings", "");
        }
        write("Search the settings", "encoder");
        press("Look");
        verify(shows("Colours") && !shows("Video encoder"));
    }

    // Also in the smallest window with the largest text (AUD-01).
    function test_sound_levels_have_room_data(): var {
        return test_everything_fits_data();
    }

    function test_sound_levels_have_room(row: var): void {
        room = row.size;
        restart("idle", "");
        Backend.receive(JSON.stringify({
            compact: row.isCompact,
            look: Object.assign({}, State.idle.look, {
                textPercent: row.textPercent
            })
        }));
        settle();
        for (const level of find(main, item => item.objectName === "level", [])) {
            verify(level.width >= 60, level.width);
        }
    }

    function test_details_are_saved(): void {
        restart("idle", "details");
        write("Title", "New");
        write("Tags", "one, two,");
        keyClick(Qt.Key_Escape);
        compare(main.page, null);
        const {
            details
        } = last("saveDetails");
        compare(details.title, "New");
        compare(details.tags, ["one", "two"]);

        restart("idle", "details");
        write("Twitch category: find", "chess");
        press("Find");
        compare(last("findCategories").text, "chess");
        press("Just Chatting");
        for (const [name, value] of [["Day", 3], ["Hour", 19], ["Minute", 5]]) {
            const choice = find(main, item => item instanceof Choice && described(item) === name, [])[0] as Choice;
            choice.currentIndex = choice.options.findIndex(option => option.value === value);
            choice.activated(choice.currentIndex);
        }
        press("Schedule");
        const now = new Date();
        compare(new Date(last("scheduleStream").time), new Date(now.getFullYear(), now.getMonth(), now.getDate() + 3, 19, 5));
        press("Send now");
        last("sendDetails");
    }

    function test_scheduled_streams_data(): var {
        const others = State.idle.settings.destinations.filter(channel => channel.service !== "youtube");
        const channels = State.idle.settings.destinations.filter(channel => channel.service === "youtube");
        const withKey = Object.assign({}, channels[0], {
            account: false
        });
        return [
            {
                tag: "account",
                destinations: others.concat([channels[0]]),
                expected: 3
            },
            {
                // Signed in, but the settings were closed without Save.
                tag: "stream key",
                destinations: others.concat([withKey]),
                expected: 3
            },
            {
                tag: "account and stream key",
                destinations: others.concat([withKey, channels[1]]),
                expected: 4
            },
            {
                tag: "no channel",
                destinations: others,
                expected: null
            }
        ];
    }

    function test_scheduled_streams(data: var): void {
        const entry = State.idle.schedules.youtube.entries[1];
        for (const isButton of [true, false]) {
            restart("idle", "details");
            Backend.receive(JSON.stringify({
                picked: {},
                settings: Object.assign({}, State.idle.settings, {
                    destinations: data.destinations
                })
            }));
            verify(!onScreen().includes("in Settings"));
            if (isButton) {
                press("Pick: " + entry.title);
            } else {
                settle();
                const title = find(main, item => item.text === entry.title, [])[0];
                reveal(title);
                mouseClick(title);
            }
            const command = last("pickUpcoming");
            compare(command.platform, "youtube");
            compare(command.id, entry.id);
            compare(command.destination, data.expected);
        }
    }

    // Signing in counts at once, so the channel must use it at once.
    function test_account_is_used_at_once(): void {
        restart("idle", "settings");
        const channels = State.idle.settings.destinations.filter(channel => channel.service === "youtube").map(channel => Object.assign({}, channel, {
                account: false
            }));
        Backend.receive(JSON.stringify({
            settings: Object.assign({}, State.idle.settings, {
                destinations: channels
            })
        }));
        settle();
        press("Quality");
        write("Horizontal bitrate", "4500");
        press("Stream");
        const note = "Press Save to use it for this channel.";
        verify(!onScreen().includes(note));
        press("Use " + State.idle.accounts.find(account => account.platform === "youtube").account);
        const {
            settings
        } = last("saveSettings");
        compare(settings.destinations.map(channel => channel.account), [true, false]);
        compare(settings.horizontal.bitrate_kbps, State.idle.settings.horizontal.bitrate_kbps, "the rest waits for Save");
        verify(main.page !== null);

        // As the app answers. A new channel is one that nobody saved yet.
        Backend.receive(JSON.stringify({
            settings: settings
        }));
        settle();
        verify(!onScreen().includes(note));
        press("Add YouTube");
        verify(onScreen().includes(note));
    }

    // One channel for both layouts (ORI-10).
    function test_youtube_channel_for_both_layouts(): void {
        restart("idle", "settings");
        const settings = Object.assign({}, State.idle.settings, {
            mode: "horizontal",
            destinations: State.idle.settings.destinations.filter(channel => channel.id === 3).map(channel => Object.assign({}, channel, {
                    account: false
                }))
        });
        Backend.receive(JSON.stringify({
            settings: settings
        }));
        settle();
        const layout = find(main, item => item instanceof Choice && described(item) === "Layout", [])[0] as Choice;
        reveal(layout);
        layout.activated(2);
        press("Save");
        const saved = last("saveSettings").settings;
        compare(saved.mode, "both");
        compare(saved.destinations.length, 1);
        const [channel] = saved.destinations;
        verify(channel.account);
        verify(channel.second_id > 3);

        // Each has its own row, and its own scheduled stream.
        const entries = State.idle.schedules.youtube.entries;
        restart("idle", "details");
        Backend.receive(JSON.stringify({
            settings: saved,
            picked: {
                [channel.second_id]: entries[1]
            }
        }));
        settle();
        verify(onScreen().includes("Go Live starts it on YouTube (vertical)."));
        verify(onScreen().includes("Each layout can have its own."));

        restart("idle", "outputs");
        Backend.receive(JSON.stringify({
            settings: saved,
            outputs: []
        }));
        settle();
        press("Start YouTube (vertical)");
        compare(last("startStream").destination, channel.second_id);
        press("Start YouTube (horizontal)");
        compare(last("startStream").destination, 3);

        // One stream key is not enough for two streams.
        restart("idle", "settings");
        Backend.receive(JSON.stringify({
            settings: saved
        }));
        settle();
        press("Use a stream key");
        press("Save");
        compare(last("saveSettings").settings.destinations[0].second_id, null);
    }

    // Restream takes both with one key and one scheduled stream.
    function test_restream_channel_for_both_layouts(): void {
        restart("idle", "settings");
        const restream = {
            id: 7,
            name: "Restream",
            layout: "horizontal",
            service: "restream",
            custom_server: "",
            enabled: true,
            account: false,
            second_id: null
        };
        Backend.receive(JSON.stringify({
            settings: Object.assign({}, State.idle.settings, {
                destinations: [restream]
            })
        }));
        settle();
        const layout = find(main, item => item instanceof Choice && described(item) === "Layout", [])[0] as Choice;
        reveal(layout);
        layout.activated(2);
        verify(onScreen().includes("Sends both layouts to Restream."));
        press("Save");
        const saved = last("saveSettings").settings;
        compare(saved.mode, "both");
        const [channel] = saved.destinations;
        verify(!channel.account, "the stream key stays");
        verify(channel.second_id > 7);
        Backend.receive(JSON.stringify({
            settings: saved
        }));
        compare(Backend.channels.map(stream => stream.layout), ["horizontal", "vertical"]);
    }

    // One of several streams has trouble (ORI-11, UI-05).
    function test_each_stream_shows_how_it_does(): void {
        restart("idle", "");
        const channel = State.idle.settings.destinations[0];
        const stream = live.outputs[0];
        const receive = (mode, outputs) => {
            Backend.receive(JSON.stringify({
                settings: Object.assign({}, State.idle.settings, {
                    mode: mode,
                    destinations: [["A", "horizontal"], ["B", "vertical"]].map(([name, layout], index) => Object.assign({}, channel, {
                            id: index + 1,
                            name: name,
                            layout: layout,
                            enabled: true,
                            second_id: null
                        }))
                }),
                outputs: outputs.map((output, index) => Object.assign({}, stream, {
                        destination: index + 1,
                        name: "AB"[index]
                    }, output))
            }));
            settle();
        };
        const shows = text => verify(find(main, item => item.text === text, []).length > 0, text);
        receive("horizontal", []);
        compare(["horizontal", "vertical"].map(Backend.streamsOf), ["wanted", "off"]);
        shows("Goes live");
        shows("Not streamed");
        receive("both", [
            {},
            {
                state: "reconnecting"
            }
        ]);
        compare(["horizontal", "vertical"].map(Backend.streamsOf), ["live", "problem"]);
        shows("Live 0:00:05");
        shows("B is reconnecting");
        shows("A 6.0 Mbps");
        shows("B reconnecting");
        receive("both", [
            {
                state: "reconnecting"
            },
            {
                state: "reconnecting"
            }
        ]);
        shows("Reconnecting");
        receive("both", [
            {},
            {
                dropped: 3
            }
        ]);
        shows("12.0 Mbps, 3.0% dropped");
        press("Streams: A 6.0 Mbps, B 6.0 Mbps, 3.0% dropped");
        verify(sheet() instanceof OutputsPage);
    }

    function test_youtube_category(): void {
        restart("idle", "details");
        const choice = find(main, item => item instanceof Choice && described(item) === "YouTube category", [])[0] as Choice;
        verify(choice);
        reveal(choice);
        choice.activated(2);
        press("Send now");
        const {
            details
        } = last("saveDetails");
        compare(details.youtube_category.id, "20");
        compare(details.youtube_category.name, "Gaming");
    }

    function test_named_files_data(): var {
        return [
            {
                tag: "Collection",
                current: "Test",
                index: 0
            },
            {
                tag: "Profile",
                current: "Default",
                index: 1
            }
        ];
    }

    function test_named_files(row: var): void {
        restart("idle", "settings scenes");
        const files = find(main, item => item instanceof NamedFiles, [])[row.index];
        const use = text => {
            settle();
            const button = find(files, item => item instanceof TextButton && item.text === text, [])[0];
            verify(button, text);
            reveal(button);
            mouseClick(button);
        };
        const name = find(files, item => item instanceof Field, [])[0];
        use("Rename");
        name.text = "Other";
        use("Save name");
        compare(last("rename" + row.tag).name, "Other");
        use("Delete");
        use("Keep");
        use("Delete");
        use("Delete");
        compare(last("delete" + row.tag).name, row.current);
        name.text = "New";
        use("Create");
        compare(last("open" + row.tag).name, "New");
        compare(commands.length, 3);
    }

    function test_own_app(): void {
        restart("signedOut", "settings");
        press("Use your own app of Twitch");
        write("Client ID", "abc");
        press("Use this app");
        compare(last("setClient").id, "abc");
        compare(last("signIn").platform, "twitch");
    }

    function test_setup(): void {
        restart("idle", "setup");
        press("Vertical");
        press("Next");
        compare(last("saveSettings").settings.mode, "vertical");
        press("Start the test");
        last("startHardwareTest");
        Backend.receive(JSON.stringify({
            hardwareTest: {
                isRunning: false,
                progress: 1,
                quality: "720p at 60 frames per second",
                lowEnd: true,
                encoder: null,
                keepsUp: true
            }
        }));
        press("Use these settings");
        compare(last("endHardwareTest").apply, true);
        press("Back");
        press("Use these settings");
        Backend.receive('{"items": [], "layout": "horizontal"}');
        press("My camera");
        last("editLayout");
        const added = last("addSource");
        compare(added.kind, "v4l2_input");
        verify(added.inCorner);
        Backend.receive(JSON.stringify({
            items: [Object.assign({}, State.idle.items[0], {
                    kind: "v4l2_input",
                    source: 77
                })],
            places: [
                {
                    scene: State.idle.scene,
                    sceneName: "",
                    layout: "vertical",
                    item: 70,
                    source: 77,
                    name: "Camera"
                }
            ]
        }));
        press("My camera");
        compare(last("removeItem").item, 70);
        press("Microphone");
        press("Bring my scenes from OBS Studio");
        Backend.finishPick("/tmp/scenes.json");
        last("importCollection");
        // Nothing was imported, so this page stays.
        press("Next");
        press("Bring my channel and quality from OBS Studio");
        Backend.finishPick("/tmp/basic.ini");
        last("importProfile");
        press("Add Twitch");
        last("finishSetup");
        verify(sheet() instanceof SettingsPage);
        const channels = (sheet() as SettingsPage).draft.destinations;
        compare(channels[channels.length - 1].service, "twitch");
    }

    function test_long_test(): void {
        restart("idle", "performance");
        const progress = {
            isRunning: true,
            minutes: 1,
            progress: 0.5,
            description: "1080p",
            report: null
        };
        Backend.receive(JSON.stringify({
            benchmark: progress
        }));
        press("Stop the test");
        last("endBenchmark");
        Backend.receive(JSON.stringify({
            benchmark: Object.assign(progress, {
                isRunning: false,
                report: {
                    passes: true,
                    lostPercent: 0.1,
                    cpu: 20,
                    memoryMb: [300, 310]
                }
            })
        }));
        press("1 minute");
        compare(last("startBenchmark").minutes, 1);
    }

    function test_shortcuts(): void {
        restart("idle", "hotkeys");
        press("End the stream: Choose");
        // This would press a button without a shortcut that waits.
        keyClick(Qt.Key_Return, Qt.ControlModifier);
        const {
            press: keys,
            action
        } = last("setHotkey");
        compare(keys.key, Qt.Key_Return);
        compare(keys.modifiers, Qt.ControlModifier);
        compare(action.app, "endLive");
        press("End the stream: Choose");
        keyClick(Qt.Key_Escape);
        verify(sheet() instanceof HotkeysPage, "Escape only ends the wait");
        keyClick(Qt.Key_Escape);
        compare(main.page, null);
    }

    function test_new_group(): void {
        restart("idle", "place");
        const choice = find(main, item => item instanceof Choice && described(item) === "Group", [])[0] as Choice;
        choice.activated(choice.options.length - 1);
        last("addGroup");
    }

    function test_escape_closes_each_page(): void {
        for (const page of pages) {
            restart("idle", page);
            keyClick(Qt.Key_Escape);
            compare(main.page, null, page);
        }
    }

    function test_panel_sizes(): void {
        main.keepSizes(true);
        main.keepSizes(false);
        last("setPanels");
    }

    function test_dialogs(): void {
        restart("idle", "settings");
        let picked = "";
        Backend.pick("open", "", "", file => picked = file);
        Backend.finishPick("/tmp/file");
        compare(picked, "/tmp/file");
        Backend.pick("open", "", "", file => picked = file);
        Backend.finishPick("");
        compare(picked, "/tmp/file", "the user cancelled");
    }

    function test_file_addresses(): void {
        compare(Backend.fileUrl("/a b/#1?.png"), "file:///a%20b/%231%3F.png");
        compare(Backend.fileUrl("C:\\a\\b.png"), "file:///C:/a/b.png");
    }

    // The app can refuse a choice, for example another profile during a stream.
    function test_a_refused_choice_goes_back(): void {
        restart("idle", "place");
        const all = find(main, item => item instanceof Choice, []);
        const choice = all.find(item => described(item) === "Transition between scenes") as Choice;
        const shown = choice.displayText;
        choice.currentIndex = 0;
        choice.activated(0);
        compare(choice.displayText, shown);
        // Other choices leave the current one as it is.
        const more = Object.assign({}, State.idle.transition);
        more.choices = [
            {
                label: "New",
                value: "new"
            },
            ...more.choices];
        Backend.receive(JSON.stringify({
            transition: more
        }));
        compare(choice.displayText, shown);
    }

    function init(): void {
        room = Qt.size(1280, 800);
        failOnWarning(/Error|not a function|Unable|undefined|loop/);
        restart("idle", "");
        forget();
    }

    function cleanupTestCase(): void {
        window.active = false;
        // For `scripts/test-ui.sh`.
        for (const command in sent) {
            console.log("COMMAND " + command);
        }
    }

    name: "Clicks"
    when: windowShown
    width: 1280
    height: 800
    visible: true

    Connections {
        target: Backend

        function onCommand(json: string): void {
            const command = JSON.parse(json);
            test.commands.push(command);
            test.sent[json] = true;
        }

        function onMenuRequested(rows: string): void {
            test.menu = JSON.parse(rows);
        }

        function onPickRequested(mode: string): void {
            test.picks.push(mode);
        }
    }

    Loader {
        id: window

        width: test.room.width
        height: test.room.height
        active: false
        sourceComponent: Main {}
    }
}
