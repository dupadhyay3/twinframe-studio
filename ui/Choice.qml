import QtQuick
import QtQuick.Controls.Basic

// A list of {label, value} choices.
ComboBox {
    id: root

    property var options: []
    property var value

    signal chosen(var value)

    implicitWidth: Theme.size(150)
    implicitHeight: Theme.controlHeight
    font.pixelSize: Theme.normal
    model: options
    textRole: "label"
    // For example a camera that is not plugged in.
    displayText: currentIndex >= 0 ? currentText : value ? "Not available now" : "Choose"
    currentIndex: options.findIndex(option => option.value === value)
    palette.text: Theme.text
    palette.buttonText: Theme.text
    palette.dark: Theme.text
    palette.window: Theme.control
    palette.base: Theme.control
    palette.mid: Theme.controlHover
    palette.midlight: Theme.controlHover
    palette.light: Theme.controlHover
    palette.highlightedText: Theme.text
    onActivated: index => chosen(options[index].value)

    background: Rectangle {
        radius: Theme.radius
        color: root.hovered ? Theme.controlHover : Theme.control
        border.width: root.visualFocus ? 2 : 0
        border.color: Theme.text
    }
}
