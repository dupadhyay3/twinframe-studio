import QtQuick

Text {
    property bool quiet: false

    color: quiet ? Theme.quiet : Theme.text
    font.pixelSize: Theme.normal
    textFormat: Text.PlainText
    elide: Text.ElideRight
    verticalAlignment: Text.AlignVCenter
}
