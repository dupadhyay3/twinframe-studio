pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

// The plugins of OBS Studio that were found (PLG-04, PLG-05).
Sheet {
    id: root

    title: "Plugins"
    bodyWidth: Theme.size(640)

    ColumnLayout {
        anchors.fill: parent
        spacing: 12

        Caption {
            Layout.fillWidth: true
            text: Backend.plugins.length > 0 ? "Changes work from the next start of the app." : "No plugins found. Install a plugin as you would for OBS Studio, or put it in the plugin folder, and start the app again."
            quiet: true
            wrapMode: Text.WordWrap
        }

        Check {
            text: "Start without any plugins, to find out whether one causes a problem"
            checked: Backend.safeMode
            onToggled: Backend.run("setSafeMode", {
                on: checked
            })
        }

        ListView {
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            model: Backend.plugins
            spacing: 10
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar {}

            delegate: ColumnLayout {
                id: row

                required property var modelData

                width: ListView.view.width - 14
                spacing: 2

                Check {
                    text: row.modelData.name
                    checked: row.modelData.on
                    onToggled: Backend.run("setPlugin", {
                        name: row.modelData.name,
                        on: checked
                    })
                }

                Caption {
                    Layout.fillWidth: true
                    Layout.leftMargin: 28
                    text: row.modelData.problem ? "Not running: " + row.modelData.problem + "." : (row.modelData.isLoaded ? "Running" : "Not running") + ", " + row.modelData.file
                    color: row.modelData.problem ? Theme.warning : Theme.quiet
                    font.pixelSize: Theme.small
                    wrapMode: Text.WrapAnywhere
                }
            }
        }

        TextButton {
            visible: Backend.pluginFolder !== null
            text: "Open the plugin folder"
            help: Backend.pluginFolder ?? ""
            onClicked: Backend.openFolder(Backend.pluginFolder)
        }
    }
}
