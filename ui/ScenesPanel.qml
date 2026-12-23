pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic

Section {
    id: root

    signal removeRequested(var scene)

    title: "Scenes"
    actions: IconButton {
        iconName: "add"
        help: "Add a scene"
        onClicked: Backend.run("addScene", {
            name: "Scene"
        })
    }

    ListView {
        anchors.fill: parent
        clip: true
        model: Backend.scenes.length
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ScrollBar {}

        delegate: ListRow {
            id: row

            required property int index
            readonly property var scene: Backend.scenes[index] ?? {
                id: 0,
                name: ""
            }

            width: ListView.view.width
            isCurrent: scene.id === Backend.scene
            Accessible.name: scene.name
            onClicked: Backend.run("selectScene", {
                scene: scene.id
            })
            onDoubleClicked: name.edit()
            Keys.onPressed: event => {
                if (event.key === Qt.Key_F2) {
                    name.edit();
                    event.accepted = true;
                }
            }

            Rename {
                id: name

                anchors.left: parent.left
                anchors.right: remove.left
                anchors.leftMargin: 12
                anchors.verticalCenter: parent.verticalCenter
                name: row.scene.name
                onRenamed: text => Backend.run("renameScene", {
                        scene: row.scene.id,
                        name: text
                    })
            }

            IconButton {
                id: remove

                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                visible: row.isCurrent && Backend.scenes.length > 1
                iconName: "remove"
                help: "Delete this scene"
                onClicked: root.removeRequested(row.scene)
            }
        }
    }
}
