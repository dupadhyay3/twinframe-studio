import QtQuick

// Draws an SVG path from a 24x24 box. When Qt draws in software (decision 35), a
// Shape that is scrolled out of view covers what is there. A Canvas does not.
Canvas {
    id: root

    property string path
    property color color
    property bool isFilled: false

    onPathChanged: requestPaint()
    onColorChanged: requestPaint()
    onWidthChanged: requestPaint()
    onPaint: {
        const pen = getContext("2d");
        pen.reset();
        pen.scale(width / 24, width / 24);
        pen.path = path;
        if (isFilled) {
            pen.fillRule = Qt.OddEvenFill;
            pen.fillStyle = color;
            pen.fill();
        } else {
            pen.lineWidth = 2;
            pen.lineCap = "round";
            pen.lineJoin = "round";
            pen.strokeStyle = color;
            pen.stroke();
        }
    }
}
