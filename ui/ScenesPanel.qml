pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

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
        anchors.top: parent.top
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: own.top
        anchors.bottomMargin: 6
        clip: true
        model: Backend.scenes.length
        boundsBehavior: Flickable.StopAtBounds
        // Rows are dragged. The wheel scrolls.
        acceptedButtons: Qt.NoButton
        cacheBuffer: 4000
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
            Accessible.name: scene.name + (air.visible ? ", on air" : "")
            onClicked: Backend.run("selectScene", {
                scene: scene.id
            })
            onDoubleClicked: name.edit()
            canMove: !name.editing
            onDropped: before => {
                const to = before > index ? before - 1 : before;
                if (before >= 0 && to !== index) {
                    Backend.run("placeScene", {
                        scene: scene.id,
                        index: to
                    });
                }
            }
            onMenuRequested: Backend.openMenu(Menus.scene(scene, () => name.edit(), () => root.removeRequested(scene)))
            Keys.onPressed: event => {
                if (event.key === Qt.Key_F2) {
                    name.edit();
                    event.accepted = true;
                }
            }

            Rename {
                id: name

                anchors.left: parent.left
                anchors.right: air.visible ? air.left : remove.left
                anchors.leftMargin: 12
                anchors.verticalCenter: parent.verticalCenter
                name: row.scene.name
                onRenamed: text => Backend.run("renameScene", {
                        scene: row.scene.id,
                        name: text
                    })
            }

            Caption {
                id: air

                anchors.right: remove.visible ? remove.left : parent.right
                anchors.rightMargin: remove.visible ? 0 : 12
                anchors.verticalCenter: parent.verticalCenter
                visible: Backend.studio?.onAir === row.scene.id
                text: "On air"
                color: Theme.liveText
                font.pixelSize: Theme.small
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

    // How one scene becomes the next (VID-03, VID-10).
    Check {
        id: own

        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: change.top
        anchors.bottomMargin: 4
        text: "Own transition for this scene"
        checked: Backend.transition.own
        onToggled: {
            Backend.run("setOwnTransition", {
                on: checked
            });
            checked = Qt.binding(() => Backend.transition.own);
        }
    }

    RowLayout {
        id: change

        function send(kind: string, duration: int): void {
            Backend.run("setTransition", {
                kind: kind,
                durationMs: duration
            });
        }

        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        spacing: 4

        Choice {
            Layout.fillWidth: true
            options: Backend.transition.choices
            value: Backend.transition.kind
            Accessible.name: "Transition between scenes"
            onChosen: value => change.send(value, Backend.transition.durationMs)
        }

        NumberField {
            Layout.preferredWidth: Theme.size(74)
            visible: !Backend.transition.isCut
            number: Backend.transition.durationMs
            unit: "ms"
            minimum: 50
            maximum: 20000
            Accessible.name: "Time of the transition in milliseconds"
            onEntered: number => change.send(Backend.transition.kind, Math.round(number))
        }

        IconButton {
            visible: Backend.transition.hasForm
            iconName: "settings"
            help: "Settings of this transition"
            onClicked: Backend.run("openTransition")
        }
    }
}
