Drawing {
    property string name

    path: Theme.icons[name] ?? ""
    color: Theme.text
    implicitWidth: Theme.size(18)
    implicitHeight: Theme.size(18)
}
