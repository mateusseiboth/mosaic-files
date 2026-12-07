import QtQuick
import Mosaic.Controls

// ARQUIVOS / locais: o telefone e cada cartão SD montado, com o espaço
// livre numa barra fina na cor de destaque.
Page {
    id: page

    property var files
    readonly property var locations: files ? JSON.parse(files.locationsJson) : []
    readonly property bool picking: files ? files.pickMode.length > 0 : false

    // No modo de escolher destino o título diz para onde vai.
    readonly property var pickTitles: ({ "": "Arquivos", copiar: "Copiar para", mover: "Mover para" })

    function openLocation(location) {
        page.stack.push(Qt.resolvedUrl("FolderPage.qml"), { files: page.files, path: location.path })
    }

    Rectangle { anchors.fill: parent; color: Theme.background }

    Label {
        id: title
        x: Theme.pageMargin
        y: Theme.margin
        text: page.files ? page.pickTitles[page.files.pickMode] : ""
        textStyle: "title"
    }
    Label {
        id: header
        x: Theme.pageMargin - 2
        anchors.top: title.bottom
        anchors.topMargin: -4
        text: "locais"
        textStyle: "huge"
    }

    ListView {
        id: list
        anchors { top: header.bottom; topMargin: Theme.margin * 2; left: parent.left; right: parent.right; bottom: parent.bottom; bottomMargin: 64.8 }
        clip: true
        model: page.locations
        spacing: Theme.margin * 2
        delegate: Tilt {
            id: row
            required property var modelData
            width: ListView.view.width
            height: col.height + 8
            onClicked: page.openLocation(modelData)

            Column {
                id: col
                x: Theme.pageMargin
                width: parent.width - Theme.pageMargin * 2
                spacing: 6

                Label {
                    width: parent.width
                    text: row.modelData.label
                    textStyle: "large"
                    wrapMode: Text.NoWrap
                    elide: Text.ElideRight
                }
                // Parte ocupada na cor de destaque sobre o trilho cinza.
                Rectangle {
                    width: parent.width
                    height: 4.5
                    color: Theme.chromeLight
                    Rectangle {
                        width: parent.width * Math.max(0, Math.min(1, row.modelData.used))
                        height: parent.height
                        color: Theme.accent
                    }
                }
                Label {
                    width: parent.width
                    text: row.modelData.space
                    textStyle: "subtle"
                }
            }
        }
    }

    // Um cartão colocado com o app aberto aparece sem precisar voltar.
    Timer {
        interval: 5000
        repeat: true
        running: page.visible && page.files !== undefined
        onTriggered: page.files.refreshLocations()
    }

    AppBar {
        visible: page.picking
        onVisibleChanged: if (!visible) expanded = false
        buttons: [ AppBarButton { icon: "dismiss"; text: "cancelar"; onClicked: page.files.cancelPick() } ]
    }
}
