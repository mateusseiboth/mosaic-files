import QtQuick
import Mosaic.Controls

// "propriedades" de um item: tipo, onde está, tamanho (somado em pastas),
// o que tem dentro e quando mudou. O tamanho de pasta é medido numa thread.
Page {
    id: page

    property var files
    property string path
    readonly property var info: files ? JSON.parse(files.propertiesJson) : ({})
    readonly property bool isLoading: info.name === undefined

    readonly property var fields: [
        { label: "tipo", value: info.kind },
        { label: "local", value: info.place },
        { label: "tamanho", value: info.size },
        { label: "contém", value: info.contents },
        { label: "modificado em", value: info.modified }
    ].filter(f => f.value)

    Component.onCompleted: if (files) files.loadProperties(path)

    Rectangle { anchors.fill: parent; color: Theme.background }

    Label {
        id: title
        x: Theme.pageMargin
        y: Theme.margin
        width: parent.width - Theme.pageMargin * 2
        text: page.info.name || ""
        textStyle: "title"
        wrapMode: Text.NoWrap
        elide: Text.ElideMiddle
    }
    Label {
        id: header
        x: Theme.pageMargin - 2
        anchors.top: title.bottom
        anchors.topMargin: -4
        text: "propriedades"
        textStyle: "huge"
    }

    ProgressBar {
        anchors { top: header.bottom; topMargin: Theme.margin; left: parent.left; right: parent.right }
        indeterminate: true
        visible: page.isLoading
    }

    Column {
        anchors { top: header.bottom; topMargin: Theme.margin * 2; left: parent.left; right: parent.right; leftMargin: Theme.pageMargin; rightMargin: Theme.pageMargin }
        spacing: Theme.margin * 1.5
        Repeater {
            model: page.fields
            delegate: Column {
                id: field
                required property var modelData
                width: parent ? parent.width : 0
                Label { width: field.width; text: field.modelData.label; textStyle: "subtle" }
                Label { width: field.width; text: field.modelData.value; textStyle: "mediumLarge" }
            }
        }
    }
}
