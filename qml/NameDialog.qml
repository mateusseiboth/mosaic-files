import QtQuick
import Mosaic.Controls

// Caixa presa no topo da tela, no mesmo desenho do MessageBox, com um campo
// de nome (nova pasta, renomear). `error` vem da validação do Rust e aparece
// debaixo do campo; com erro o botão de confirmar fica apagado.
Item {
    id: dlg

    property string title
    property string error
    property string confirmText: "salvar"
    property alias text: field.text
    property bool open: false
    signal accepted(string name)

    function show(initial) {
        field.text = initial
        open = true
        field.forceActiveFocus()
    }
    function close() {
        open = false
        Qt.inputMethod.hide()
    }
    function submit() {
        if (error.length > 0) return
        accepted(field.text)
    }

    anchors.fill: parent
    z: 100
    visible: opacity > 0
    opacity: open ? 1 : 0
    Behavior on opacity { NumberAnimation { duration: Theme.durationFast } }

    Rectangle {
        anchors.fill: parent
        color: "#99000000"
        MouseArea { anchors.fill: parent; onClicked: dlg.close() }
    }

    Rectangle {
        id: panel
        width: parent.width
        height: content.height + Theme.pageMargin * 2
        color: Theme.chrome
        // Desce girando a partir da borda de cima, como o MessageBox.
        transform: Rotation {
            origin.y: 0
            axis { x: 1; y: 0; z: 0 }
            angle: dlg.open ? 0 : -60
            Behavior on angle { NumberAnimation { duration: Theme.durationNormal; easing.type: Easing.OutCubic } }
        }
        MouseArea { anchors.fill: parent }

        Column {
            id: content
            x: Theme.pageMargin
            y: Theme.pageMargin
            width: parent.width - Theme.pageMargin * 2
            spacing: Theme.margin * 1.5

            Label { width: parent.width; text: dlg.title; textStyle: "large" }

            TextBox {
                id: field
                width: parent.width
                onAccepted: dlg.submit()
            }

            Label {
                width: parent.width
                visible: dlg.error.length > 0
                text: dlg.error
                textStyle: "subtle"
                color: Theme.error
            }

            Row {
                width: parent.width
                spacing: Theme.margin
                Button {
                    width: (parent.width - Theme.margin) / 2
                    text: dlg.confirmText
                    enabled: dlg.error.length === 0
                    onClicked: dlg.submit()
                }
                Button {
                    width: (parent.width - Theme.margin) / 2
                    text: "cancelar"
                    onClicked: dlg.close()
                }
            }
        }
    }
}
