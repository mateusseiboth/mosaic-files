import QtQuick
import Mosaic.Controls

// "classificar por": lista em tela cheia, como o seletor do telefone; a
// opção atual fica na cor de destaque. Tocar escolhe e volta.
Page {
    id: page

    property var files
    readonly property var options: ["nome", "data", "tamanho", "tipo"]

    function choose(key) {
        page.files.sortKey = key
        page.stack.pop()
    }

    Rectangle { anchors.fill: parent; color: Theme.background }

    Label {
        id: title
        x: Theme.pageMargin
        y: Theme.margin
        text: "Classificar por"
        textStyle: "title"
    }

    Column {
        anchors { top: title.bottom; topMargin: Theme.margin * 3; left: parent.left; right: parent.right }
        Repeater {
            model: page.options
            delegate: Tilt {
                id: option
                required property string modelData
                width: parent ? parent.width : 0
                height: 64
                onClicked: page.choose(modelData)
                Text {
                    x: Theme.pageMargin
                    anchors.verticalCenter: parent.verticalCenter
                    text: option.modelData
                    color: page.files && page.files.sortKey === option.modelData ? Theme.accent : Theme.foreground
                    font.family: Theme.fontFamily
                    font.pixelSize: Theme.fontExtraLarge
                    font.weight: Font.Light
                }
            }
        }
    }
}
