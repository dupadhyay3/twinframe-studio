pragma ComponentBehavior: Bound

import QtQuick

// M0 prototype panel: proves that Qt Quick runs beside the libobs preview and
// plugin docks, and that its buttons reach Rust.
Rectangle {
    id: root

    property int currentScene: 0

    signal sceneChosen(int index)

    color: "#202024"

    Row {
        anchors.centerIn: parent
        spacing: 12

        Repeater {
            model: ["Scene 1", "Scene 2"]

            Rectangle {
                id: button

                required property int index
                required property string modelData

                function choose() {
                    root.sceneChosen(index);
                }

                width: 160
                height: 48
                radius: 8
                color: root.currentScene === index ? "#5b5bd6" : "#34343a"
                border.width: activeFocus ? 2 : 0
                border.color: "white"
                activeFocusOnTab: true
                Accessible.role: Accessible.Button
                Accessible.name: modelData
                Accessible.onPressAction: choose()
                Keys.onSpacePressed: choose()
                Keys.onReturnPressed: choose()

                Text {
                    anchors.centerIn: parent
                    text: button.modelData
                    color: "white"
                    font.pixelSize: 16
                }

                TapHandler {
                    onTapped: button.choose()
                }
            }
        }
    }
}
