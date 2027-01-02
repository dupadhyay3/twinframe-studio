import QtQuick

// A number that is sent when the user finishes typing.
Field {
    id: root

    property real number: 0
    property int decimals: 0
    property real minimum: -100000
    property real maximum: 100000
    // Shown after the number.
    property string unit

    signal entered(real number)

    text: number.toFixed(decimals)
    horizontalAlignment: TextInput.AlignRight
    rightPadding: unit ? mark.width + 12 : 8
    onEditingFinished: {
        const typed = Number(text.replace(",", "."));
        const valid = text.trim() !== "" && Number.isFinite(typed);
        const next = valid ? Math.min(maximum, Math.max(minimum, typed)) : number;
        text = Qt.binding(() => root.number.toFixed(root.decimals));
        if (Math.abs(next - number) > 1e-9) {
            entered(next);
        }
    }

    Caption {
        id: mark

        visible: root.unit !== ""
        anchors.right: parent.right
        anchors.rightMargin: 8
        anchors.verticalCenter: parent.verticalCenter
        text: root.unit
        quiet: true
    }
}
