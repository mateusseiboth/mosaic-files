import QtQuick
import QtQuick.Window
import Mosaic.Controls
import Mosaic.Files

Window {
    id: win
    width: 432
    height: 960
    visible: true
    visibility: Qt.platform.pluginName === "eglfs" ? Window.FullScreen : Window.Windowed
    color: Theme.background
    title: "Arquivos"

    Files { id: files }

    readonly property real topInset: Qt.platform.pluginName === "wayland" ? 0 : 26

    function openFolder(path) {
        stack.push(Qt.resolvedUrl("FolderPage.qml"), { files: files, path: path })
    }

    PageStack {
        id: stack
        anchors.fill: parent
        anchors.topMargin: win.topInset
        Component.onCompleted: {
            push(Qt.resolvedUrl("HomePage.qml"), { files: files })
            // Aberto numa pasta pelo sistema (o %U do .desktop).
            if (files.startPath.length > 0) win.openFolder(files.startPath)
        }
    }

    // Copiar, mover e excluir: o item atual e a barra, no topo da tela.
    Rectangle {
        id: banner
        visible: files.busy
        z: 50
        anchors { left: parent.left; right: parent.right; top: parent.top; topMargin: win.topInset }
        height: bannerContent.height + Theme.margin * 2
        color: Theme.chrome
        MouseArea { anchors.fill: parent }

        Column {
            id: bannerContent
            x: Theme.pageMargin
            y: Theme.margin
            width: parent.width - Theme.pageMargin * 2
            spacing: 8
            Label {
                width: parent.width
                text: files.progressText
                textStyle: "subtle"
                wrapMode: Text.NoWrap
                elide: Text.ElideMiddle
            }
            ProgressBar { width: parent.width; value: files.progress }
        }
    }

    MessageBox {
        id: error
        title: "Arquivos"
        buttons: ["ok"]
    }
    Connections {
        target: files
        function onFailed(message) { error.message = message; error.show() }
    }

    // Development: `--screenshots=<dir>` walks through the main views
    // (use with MOSAIC_FILES_DEMO=1).
    Timer {
        readonly property string dir: {
            const a = Qt.application.arguments.find(s => s.startsWith("--screenshots="))
            return a ? a.split("=")[1] : ""
        }
        property int step: 0
        interval: 1300
        repeat: true
        running: dir.length > 0
        onTriggered: {
            const save = n => win.contentItem.grabToImage(r => r.saveToFile(dir + "/" + n + ".png"))
            const phone = JSON.parse(files.locationsJson)[0].path
            const steps = [
                () => {},
                () => save("home"),
                () => win.openFolder(phone),
                () => save("phone"),
                () => win.openFolder(phone + "/Documentos"),
                () => save("folder"),
                () => stack.currentItem.selectFirst(),
                () => save("select"),
                () => { stack.currentItem.clearSelection(); stack.currentItem.openProperties(phone + "/Documentos/Trabalho") },
                () => save("properties"),
                () => { stack.pop(); stack.currentItem.askNewFolder() },
                () => save("new-folder"),
            ]
            if (step < steps.length) steps[step]()
            else Qt.quit()
            step++
        }
    }
}
