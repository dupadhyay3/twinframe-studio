import QtQuick
import QtQuick.Layouts

// How the computer copes (UX-10).
Rectangle {
    id: root

    readonly property var numbers: Backend.statistics

    function share(part: var, all: var): string {
        return all > 0 ? (100 * part / all).toFixed(1) + "%" : "0%";
    }

    implicitHeight: Theme.size(26)
    color: Theme.panel

    RowLayout {
        anchors.fill: parent
        anchors.leftMargin: 14
        anchors.rightMargin: 14
        spacing: 20

        Caption {
            Layout.fillWidth: true
            text: Backend.collection + ", " + Backend.profile
            quiet: true
            font.pixelSize: Theme.small
        }

        Caption {
            visible: root.width >= Theme.size(640)
            text: "Processor " + (root.numbers.cpu ?? 0).toFixed(0) + "%"
            quiet: true
            font.pixelSize: Theme.small
        }

        Caption {
            visible: root.width >= Theme.size(640)
            text: "Memory " + (root.numbers.memoryMb ?? 0) + " MB"
            quiet: true
            font.pixelSize: Theme.small
        }

        Caption {
            text: "Drawn late " + root.share(root.numbers.lagged, root.numbers.drawn)
            quiet: true
            font.pixelSize: Theme.small
        }

        Caption {
            text: "Not encoded " + root.share(root.numbers.skipped, root.numbers.encoded)
            quiet: true
            font.pixelSize: Theme.small
        }
    }
}
