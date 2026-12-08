import QtQuick
import Mosaic.Controls

// Uma linha da lista: quadrado com o ícone do tipo (na cor de destaque se
// for pasta), nome e a linha sutil com data e tamanho. No modo de seleção a
// linha desliza para a direita e a caixa de marcar aparece à esquerda.
Tilt {
    id: row

    property var entry: ({})
    property bool selecting: false
    property bool selected: false
    // Escolhendo destino: arquivos ficam apagados e não abrem.
    property bool dimmed: false

    readonly property real checkSpace: 50
    readonly property string subtitle: entry.place ? entry.place : (entry.detail || "")

    implicitWidth: 400
    height: 62
    opacity: dimmed ? 0.4 : 1
    tiltEnabled: !dimmed

    Rectangle {
        id: box
        width: 29
        height: 29
        x: Theme.pageMargin + (row.selecting ? 0 : -row.checkSpace)
        anchors.verticalCenter: parent.verticalCenter
        opacity: row.selecting ? 1 : 0
        color: "transparent"
        border.color: Theme.foreground
        border.width: 2.7
        Behavior on x { NumberAnimation { duration: Theme.durationNormal; easing.type: Easing.OutCubic } }
        Behavior on opacity { NumberAnimation { duration: Theme.durationFast } }
        Icon {
            anchors.centerIn: parent
            name: "checkmark"
            size: 22
            visible: row.selected
        }
    }

    Item {
        id: content
        x: Theme.pageMargin + (row.selecting ? row.checkSpace : 0)
        width: row.width - Theme.pageMargin * 2 - (row.selecting ? row.checkSpace : 0)
        height: row.height
        Behavior on x { NumberAnimation { duration: Theme.durationNormal; easing.type: Easing.OutCubic } }

        Rectangle {
            id: tile
            width: 48
            height: 48
            anchors.verticalCenter: parent.verticalCenter
            color: row.entry.is_folder ? Theme.accent : Theme.chromeLight
            Icon {
                anchors.centerIn: parent
                name: row.entry.icon || "document"
                size: 26
                // Branco sobre a pasta na cor de destaque; no arquivo, a cor do tema.
                color: row.entry.is_folder ? "#ffffff" : Theme.foreground
            }
        }

        Column {
            anchors.left: tile.right
            anchors.leftMargin: 14
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            spacing: -2
            Text {
                width: parent.width
                text: row.entry.name || ""
                elide: Text.ElideRight
                color: Theme.foreground
                font.family: Theme.fontFamily
                font.pixelSize: Theme.fontMediumLarge
            }
            Text {
                width: parent.width
                text: row.subtitle
                elide: Text.ElideMiddle
                color: Theme.subtle
                font.family: Theme.fontFamily
                font.pixelSize: Theme.fontSmall
            }
        }
    }
}
