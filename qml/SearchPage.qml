import QtQuick
import Mosaic.Controls

// "localizar": procura pelo nome na pasta atual e nas de dentro, enquanto
// digita. Cada resultado mostra a pasta onde está.
Page {
    id: page

    property var files
    property string root
    readonly property var results: files ? JSON.parse(files.searchJson) : []
    readonly property bool hasQuery: query.text.trim().length > 0

    function activate(entry) {
        if (entry.is_folder) {
            page.stack.push(Qt.resolvedUrl("FolderPage.qml"), { files: page.files, path: entry.path })
            return
        }
        page.files.open(entry.path)
    }

    Component.onCompleted: {
        page.files.find("", "")
        query.forceActiveFocus()
    }
    Component.onDestruction: if (page.files) page.files.find("", "")

    Rectangle { anchors.fill: parent; color: Theme.background }

    Label {
        id: title
        x: Theme.pageMargin
        y: Theme.margin
        width: parent.width - Theme.pageMargin * 2
        text: page.files ? page.files.breadcrumb(page.root) : ""
        textStyle: "title"
        wrapMode: Text.NoWrap
        elide: Text.ElideLeft
    }

    TextBox {
        id: query
        anchors { top: title.bottom; topMargin: Theme.margin * 1.5; left: parent.left; right: parent.right; margins: Theme.pageMargin }
        placeholder: "localizar"
        onTextChanged: debounce.restart()
        onAccepted: { debounce.stop(); page.files.find(page.root, query.text) }
    }

    // Espera a pessoa parar de digitar antes de procurar.
    Timer {
        id: debounce
        interval: 350
        onTriggered: page.files.find(page.root, query.text)
    }

    ProgressBar {
        id: busy
        anchors { top: query.bottom; topMargin: Theme.margin; left: parent.left; right: parent.right }
        indeterminate: true
        visible: page.files ? page.files.searching : false
    }

    Label {
        visible: page.hasQuery && page.files && !page.files.searching && !debounce.running && page.results.length === 0
        x: Theme.pageMargin
        anchors.top: busy.bottom
        anchors.topMargin: Theme.margin
        text: "Nenhum item encontrado."
        textStyle: "subtle"
    }

    ListView {
        anchors { top: busy.bottom; topMargin: Theme.margin; left: parent.left; right: parent.right; bottom: parent.bottom }
        clip: true
        model: page.results
        spacing: 4
        delegate: EntryRow {
            required property var modelData
            width: ListView.view.width
            entry: modelData
            onClicked: page.activate(modelData)
        }
    }
}
