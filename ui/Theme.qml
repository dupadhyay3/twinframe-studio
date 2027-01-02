pragma Singleton

import QtQuick

// Shared colours, sizes and icons (UI-09). bridge.cpp has the same colours, and
// the same rule for when they are light, for Qt Widgets (UI-07).
QtObject {
    readonly property string choice: Backend.look.theme
    readonly property bool isLight: choice === "light" || choice === "system" && Application.styleHints.colorScheme === Qt.ColorScheme.Light

    readonly property color window: isLight ? "#eeeef2" : "#17171c"
    readonly property color panel: isLight ? "#ffffff" : "#1f1f26"
    readonly property color control: isLight ? "#e4e4ea" : "#2a2a33"
    readonly property color controlHover: isLight ? "#d6d6df" : "#363641"
    readonly property color line: isLight ? "#c4c4cf" : "#33333d"
    // Of what the user can fill in or choose: 3:1 against what is around it.
    readonly property color edge: isLight ? "#82828f" : "#747484"
    readonly property color text: isLight ? "#1b1b21" : "#f2f2f5"
    readonly property color quiet: isLight ? "#5c5c69" : "#a3a3b2"
    readonly property color accent: isLight ? "#5b51f0" : "#675efa"
    readonly property color live: isLight ? "#cc1f38" : "#dd2c45"
    // The same two for text and icons: 4.5:1.
    readonly property color accentText: isLight ? accent : "#9d97ff"
    readonly property color liveText: isLight ? live : "#ff7284"
    readonly property color good: isLight ? "#1f9d5b" : "#35c47c"
    readonly property color warning: isLight ? "#a86a00" : "#f0b13c"
    readonly property color error: isLight ? "#fbd9de" : "#721926"
    // Text and icons on the accent and live colours.
    readonly property color onStrong: "#ffffff"

    readonly property int gap: 8
    readonly property int radius: 6
    readonly property int controlHeight: size(32)
    readonly property int small: size(12)
    readonly property int normal: size(13)
    readonly property int large: size(16)
    readonly property int title: size(22)

    // Drawn in a 24x24 box with a 2 pixel line.
    readonly property var icons: ({
            add: "M12 5V19M5 12H19",
            remove: "M5 7H19M10 7V4H14V7M7 7L8 20H16L17 7",
            up: "M6 15L12 9L18 15",
            down: "M6 9L12 15L18 9",
            right: "M9 6L15 12L9 18",
            visible: "M2 12C6 5 18 5 22 12C18 19 6 19 2 12ZM9 12A3 3 0 1 0 15 12A3 3 0 1 0 9 12",
            hidden: "M2 12C6 5 18 5 22 12C18 19 6 19 2 12ZM4 20L20 4",
            locked: "M6 11H18V20H6ZM8 11V8A4 4 0 0 1 16 8V11",
            unlocked: "M6 11H18V20H6ZM8 11V8A4 4 0 0 1 15.5 6",
            linked: "M9 15L15 9M11 7L13 5A4 4 0 0 1 19 11L17 13M13 17L11 19A4 4 0 0 1 5 13L7 11",
            unlinked: "M11 7L13 5A4 4 0 0 1 19 11L17 13M13 17L11 19A4 4 0 0 1 5 13L7 11M4 4L20 20",
            sound: "M4 9H8L13 5V19L8 15H4ZM16 9A4 4 0 0 1 16 15",
            muted: "M4 9H8L13 5V19L8 15H4ZM16 9L21 15M21 9L16 15",
            settings: "M4 7H13M17 7H20M4 17H7M11 17H20M13 7A2 2 0 1 0 17 7A2 2 0 1 0 13 7M7 17A2 2 0 1 0 11 17A2 2 0 1 0 7 17",
            check: "M5 13L10 18L19 7",
            close: "M6 6L18 18M18 6L6 18",
            centre: "M12 3V8M12 16V21M3 12H8M16 12H21M10 12A2 2 0 1 0 14 12A2 2 0 1 0 10 12",
            flipAcross: "M12 3V21M9 7L3 17H9ZM15 7L21 17H15Z",
            flipDown: "M3 12H21M7 9L17 3V9ZM7 15L17 21V15Z",
            copy: "M9 9H20V20H9ZM6 15H4V4H15V6",
            paste: "M8 5H5V21H19V5H16M8 3H16V7H8Z",
            pause: "M8 5V19M16 5V19",
            resume: "M8 5L19 12L8 19Z",
            record: "M7 12A5 5 0 1 0 17 12A5 5 0 1 0 7 12",
            replay: "M5 12A7 7 0 1 0 8 6.3M8 2V7H13",
            edit: "M5 19L6 15L16 5L19 8L9 18Z"
        })

    // Grows with the text.
    function size(pixels: real): int {
        return Math.round(pixels * Backend.look.textPercent / 100);
    }

    readonly property string fixedFont: ({
            windows: "Consolas",
            osx: "Menlo"
        })[Qt.platform.os] ?? "monospace"
}
