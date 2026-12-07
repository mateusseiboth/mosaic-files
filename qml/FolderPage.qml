import QtQuick
import Mosaic.Controls

// Uma pasta: o caminho em small caps no título ("TELEFONE > DOCUMENTOS"), o
// nome grande no cabeçalho e a lista de itens. Três modos, cada um com a
// sua AppBar: normal, selecionando (caixas à esquerda) e escolhendo o
// destino de mover/copiar.
Page {
    id: page

    property var files
    property string path

    property bool selecting: false
    property var selected: ({})          // caminho -> true
    readonly property var selectedPaths: Object.keys(selected)
    readonly property int selectedCount: selectedPaths.length
    readonly property bool picking: files ? files.pickMode.length > 0 : false

    readonly property var entries: {
        if (!files) return []
        // revision e sortKey entram na conta: a lista se refaz quando mudam.
        const revision = files.revision
        const sortKey = files.sortKey
        return JSON.parse(files.list(path))
    }

    // ---- Navegação

    function openFolder(folderPath) {
        page.stack.push(Qt.resolvedUrl("FolderPage.qml"), { files: page.files, path: folderPath })
    }

    function activate(entry) {
        if (page.selecting) return toggle(entry.path)
        if (entry.is_folder) return openFolder(entry.path)
        if (page.picking) return
        page.files.open(entry.path)
    }

    function openSort() {
        page.stack.push(Qt.resolvedUrl("SortPage.qml"), { files: page.files })
    }

    function openSearch() {
        page.stack.push(Qt.resolvedUrl("SearchPage.qml"), { files: page.files, root: page.path })
    }

    function openProperties(itemPath) {
        page.stack.push(Qt.resolvedUrl("PropertiesPage.qml"), { files: page.files, path: itemPath })
    }

    // ---- Seleção

    function toggle(itemPath) {
        const next = Object.assign({}, page.selected)
        const wasSelected = next[itemPath] === true
        delete next[itemPath]
        if (!wasSelected) next[itemPath] = true
        page.selected = next
    }

    function startSelection(entry) {
        if (page.picking) return
        page.selecting = true
        toggle(entry.path)
    }

    function selectAll() {
        const all = {}
        page.entries.forEach(e => all[e.path] = true)
        page.selected = all
    }

    function selectFirst() {
        if (page.entries.length === 0) return
        startSelection(page.entries[0])
    }

    function clearSelection() {
        page.selecting = false
        page.selected = ({})
    }

    function nameOf(itemPath) {
        const found = page.entries.find(e => e.path === itemPath)
        return found ? found.name : ""
    }

    function selectedJson() {
        return JSON.stringify(page.selectedPaths)
    }

    function startPick(mode) {
        page.files.startPick(mode, selectedJson())
        clearSelection()
    }

    function deleteSelected() {
        page.files.deleteItems(selectedJson())
        clearSelection()
    }

    // ---- Nova pasta e renomear: o mesmo diálogo, com a ação escolhida no mapa.

    property string dialogMode: ""
    property string renamingPath: ""
    readonly property string renamingName: nameOf(renamingPath)

    readonly property var nameActions: ({
        nova: name => page.files.createFolder(page.path, name),
        renomear: name => page.files.rename(page.renamingPath, name)
    })

    function askNewFolder() {
        page.dialogMode = "nova"
        nameDialog.title = "Nova pasta"
        nameDialog.confirmText = "criar"
        nameDialog.show(page.files.suggestFolderName(page.path))
    }

    function askRename() {
        page.dialogMode = "renomear"
        page.renamingPath = page.selectedPaths[0]
        nameDialog.title = "Renomear"
        nameDialog.confirmText = "salvar"
        nameDialog.show(page.renamingName)
    }

    function submitName(name) {
        const action = page.nameActions[page.dialogMode]
        if (!action || !action(name)) return
        nameDialog.close()
        clearSelection()
    }

    // ---- Voltar fecha primeiro o que está aberto nesta página.

    function closeTransient() {
        if (nameDialog.open) { nameDialog.close(); return true }
        if (confirmDelete.open) { confirmDelete.close(-1); return true }
        if (page.selecting) { clearSelection(); return true }
        return false
    }

    focus: true
    Keys.onBackPressed: (e) => { e.accepted = page.closeTransient() }
    Keys.onEscapePressed: (e) => { e.accepted = page.closeTransient() }

    Rectangle { anchors.fill: parent; color: Theme.background }

    Label {
        id: title
        x: Theme.pageMargin
        y: Theme.margin
        width: parent.width - Theme.pageMargin * 2
        text: page.files ? page.files.breadcrumb(page.path) : ""
        textStyle: "title"
        wrapMode: Text.NoWrap
        elide: Text.ElideLeft
    }
    Label {
        id: header
        x: Theme.pageMargin - 2
        width: parent.width - Theme.pageMargin * 2
        anchors.top: title.bottom
        anchors.topMargin: -4
        text: page.files ? page.files.folderName(page.path) : ""
        textStyle: "huge"
        wrapMode: Text.NoWrap
        elide: Text.ElideRight
    }

    Label {
        visible: page.entries.length === 0
        x: Theme.pageMargin
        anchors.top: header.bottom
        anchors.topMargin: Theme.margin
        text: "Esta pasta está vazia."
        textStyle: "subtle"
    }

    ListView {
        id: list
        anchors { top: header.bottom; topMargin: Theme.margin; left: parent.left; right: parent.right; bottom: parent.bottom; bottomMargin: 64.8 }
        clip: true
        model: page.entries
        spacing: 4
        delegate: EntryRow {
            required property var modelData
            width: ListView.view.width
            entry: modelData
            selecting: page.selecting
            selected: page.selected[modelData.path] === true
            dimmed: page.picking && !modelData.is_folder
            onClicked: page.activate(modelData)
            onPressAndHold: page.startSelection(modelData)
        }
    }

    AppBar {
        id: normalBar
        visible: !page.selecting && !page.picking
        onVisibleChanged: if (!visible) expanded = false
        buttons: [
            AppBarButton { icon: "multiselect"; text: "selecionar"; enabled: page.entries.length > 0; onClicked: page.selecting = true },
            AppBarButton { icon: "folder_add"; text: "nova pasta"; onClicked: page.askNewFolder() },
            AppBarButton { icon: "arrow_sort"; text: "classificar"; onClicked: page.openSort() },
            AppBarButton { icon: "search"; text: "localizar"; onClicked: page.openSearch() }
        ]
    }

    AppBar {
        id: selectBar
        visible: page.selecting
        onVisibleChanged: if (!visible) expanded = false
        buttons: [
            AppBarButton { icon: "share"; text: "compartilhar"; enabled: page.selectedCount > 0; onClicked: page.files.share(page.selectedJson()) },
            AppBarButton { icon: "delete"; text: "excluir"; enabled: page.selectedCount > 0 && !page.files.busy; onClicked: confirmDelete.show() },
            AppBarButton { icon: "folder_arrow_right"; text: "mover"; enabled: page.selectedCount > 0 && !page.files.busy; onClicked: page.startPick("mover") },
            AppBarButton { icon: "copy"; text: "copiar"; enabled: page.selectedCount > 0 && !page.files.busy; onClicked: page.startPick("copiar") }
        ]
        menuItems: [
            AppBarMenuItem { text: "selecionar tudo"; onTriggered: page.selectAll() },
            AppBarMenuItem { text: "renomear"; enabled: page.selectedCount === 1; onTriggered: page.askRename() },
            AppBarMenuItem { text: "propriedades"; enabled: page.selectedCount === 1; onTriggered: page.openProperties(page.selectedPaths[0]) }
        ]
    }

    AppBar {
        id: pickBar
        visible: page.picking
        onVisibleChanged: if (!visible) expanded = false
        buttons: [
            AppBarButton {
                icon: "checkmark"
                text: page.files && page.files.pickMode === "mover" ? "mover aqui" : "copiar aqui"
                enabled: page.files ? !page.files.busy : false
                onClicked: page.files.finishPick(page.path)
            },
            AppBarButton { icon: "folder_add"; text: "nova pasta"; onClicked: page.askNewFolder() },
            AppBarButton { icon: "dismiss"; text: "cancelar"; onClicked: page.files.cancelPick() }
        ]
    }

    MessageBox {
        id: confirmDelete
        title: page.selectedCount === 1
               ? "Excluir " + page.nameOf(page.selectedPaths[0]) + "?"
               : "Excluir " + page.selectedCount + " itens?"
        buttons: ["excluir", "cancelar"]
        onClosed: (i) => { if (i === 0) page.deleteSelected() }
    }

    NameDialog {
        id: nameDialog
        error: open && page.files
               ? page.files.validateName(page.path, text, page.dialogMode === "renomear" ? page.renamingName : "")
               : ""
        onAccepted: (name) => page.submitName(name)
    }
}
