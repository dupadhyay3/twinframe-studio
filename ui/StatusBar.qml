import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

// How the computer copes (UX-10). Opens the details.
AbstractButton {
    id: root

    property bool canOpen: true

    readonly property var numbers: Backend.statistics
    readonly property bool isWide: width >= Theme.size(560)

    signal opened

    function share(part: var, all: var): string {
        return all > 0 ? (100 * part / all).toFixed(1) + "%" : "0%";
    }

    implicitHeight: Theme.size(26)
    enabled: canOpen
    leftPadding: 14
    rightPadding: 14
    Accessible.name: "Performance"
    ToolTip.visible: hovered
    ToolTip.text: "Show what each source costs"
    ToolTip.delay: 600
    Keys.onReturnPressed: clicked()
    onClicked: opened()

    background: Rectangle {
        color: root.hovered ? Theme.control : Theme.panel
        border.width: root.visualFocus ? 2 : 0
        border.color: Theme.text
    }

    contentItem: RowLayout {
        spacing: 20

        Item {
            visible: !root.isWide
            Layout.fillWidth: true
        }

        Caption {
            visible: root.isWide
            Layout.fillWidth: true
            text: Backend.collection + ", " + Backend.profile
            quiet: true
            font.pixelSize: Theme.small
        }

        AbstractButton {
            id: update

            visible: Backend.updates.newVersion !== null
            text: "Version " + Backend.updates.newVersion + " is available"
            Accessible.name: text
            Keys.onReturnPressed: clicked()
            onClicked: Backend.openDownloads()

            contentItem: Caption {
                text: update.text
                color: Theme.accentText
                font.pixelSize: Theme.small
                font.underline: update.hovered || update.visualFocus
            }
        }

        Caption {
            visible: (root.numbers.diskFreeGb ?? null) !== null && (root.isWide || root.numbers.diskFreeGb < 3)
            text: root.numbers.diskFreeGb + " GB free"
            color: root.numbers.diskFreeGb < 3 ? Theme.warning : Theme.quiet
            font.pixelSize: Theme.small
            Accessible.name: text + " on the disk with the recordings"
        }

        Caption {
            visible: root.width >= Theme.size(880)
            text: "Processor " + (root.numbers.cpu ?? 0).toFixed(0) + "%"
            quiet: true
            font.pixelSize: Theme.small
        }

        Caption {
            visible: root.width >= Theme.size(880)
            text: "Memory " + (root.numbers.memoryMb ?? 0) + " MB"
            quiet: true
            font.pixelSize: Theme.small
        }

        Caption {
            visible: root.isWide || !update.visible
            text: "Drawn late " + root.share(root.numbers.lagged, root.numbers.drawn)
            quiet: true
            font.pixelSize: Theme.small
        }

        Caption {
            visible: root.isWide || !update.visible
            text: "Not encoded " + root.share(root.numbers.skipped, root.numbers.encoded)
            quiet: true
            font.pixelSize: Theme.small
        }
    }
}
