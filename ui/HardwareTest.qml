import QtQuick
import QtQuick.Layouts

// Finds the best quality that this computer can stream (UX-01).
ColumnLayout {
    id: root

    readonly property var test: Backend.hardwareTest

    function result(): string {
        if (!test.keepsUp) {
            return "This computer has trouble even at " + test.quality + ". Close other programs and try again, or stream one layout instead of both.";
        }
        const softer = test.lowEnd ? " It uses the settings for weak computers." : "";
        return "Your computer can stream " + test.quality + ", encoded by the " + (test.encoder ?? "processor") + "." + softer + "\n\nGames need a part of the computer as well. If it cannot keep up during a stream, the app tells you and suggests lighter settings.";
    }

    spacing: 14

    Caption {
        Layout.fillWidth: true
        text: !root.test ? "This finds the best quality that your computer can stream. It takes up to 40 seconds and sends nothing to the internet." : root.test.isRunning ? "Trying " + root.test.quality + "." : root.result()
        wrapMode: Text.WordWrap
    }

    Rectangle {
        visible: root.test?.isRunning ?? false
        Layout.fillWidth: true
        implicitHeight: 6
        radius: 3
        color: Theme.control

        Rectangle {
            width: parent.width * Math.max(0.04, root.test?.progress ?? 0)
            height: parent.height
            radius: 3
            color: Theme.accent
        }
    }

    TextButton {
        visible: !root.test?.isRunning
        text: root.test ? "Test again" : "Start the test"
        colour: root.test ? Theme.control : Theme.accent
        onClicked: Backend.run("startHardwareTest")
    }
}
