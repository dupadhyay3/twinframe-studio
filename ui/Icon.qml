import QtQuick
import QtQuick.Shapes

Item {
    id: root

    property string name
    property color color: Theme.text

    implicitWidth: Theme.size(18)
    implicitHeight: Theme.size(18)

    Shape {
        width: 24
        height: 24
        scale: root.width / 24
        transformOrigin: Item.TopLeft
        preferredRendererType: Shape.CurveRenderer

        ShapePath {
            strokeColor: root.color
            strokeWidth: 2
            fillColor: "transparent"
            capStyle: ShapePath.RoundCap
            joinStyle: ShapePath.RoundJoin

            PathSvg {
                path: Theme.icons[root.name] ?? ""
            }
        }
    }
}
