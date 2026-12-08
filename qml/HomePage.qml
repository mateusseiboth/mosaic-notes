import QtQuick
import Mosaic.Controls

// NOTAS: pivot recentes | blocos sobre a faixa na cor de destaque. Barra:
// nova, localizar e fixar (escolher notas para fixar na tela inicial).
// Selecionando: caixas de seleção, fixar e excluir.
Page {
    id: page

    property var notes
    property alias pivot: pivot

    readonly property var recent: notes ? JSON.parse(notes.recentJson) : []
    readonly property var sections: notes ? JSON.parse(notes.sectionsJson) : []

    property bool selecting: false
    // id → true para as marcadas.
    property var selected: ({})
    readonly property var selectedIds: Object.keys(selected)

    function openNote(id) {
        page.stack.push(Qt.resolvedUrl("NotePage.qml"), { notes: page.notes, noteId: id })
    }
    function newNote(section) {
        page.stack.push(Qt.resolvedUrl("NotePage.qml"), { notes: page.notes, noteId: "", section: section || "" })
    }
    function openSection(name) {
        page.stack.push(Qt.resolvedUrl("SectionPage.qml"), { notes: page.notes, section: name })
    }
    function openSearch() {
        page.stack.push(Qt.resolvedUrl("SearchPage.qml"), { notes: page.notes })
    }
    function newSection() {
        page.stack.push(Qt.resolvedUrl("NewSectionPage.qml"), { notes: page.notes })
    }

    function startSelecting() {
        selected = {}
        selecting = true
        pivot.goTo(0)
        backTrap.forceActiveFocus()
    }
    function stopSelecting() {
        selecting = false
        selected = {}
        page.stack.forceActiveFocus()
    }
    function toggle(id) {
        const s = Object.assign({}, selected)
        const wasChecked = !!s[id]
        delete s[id]
        if (!wasChecked) s[id] = true
        selected = s
    }
    function pick(id) {
        if (selecting) return toggle(id)
        openNote(id)
    }
    function pinSelected() {
        notes.pinNotes(JSON.stringify(selectedIds))
        stopSelecting()
    }
    function deleteSelected() {
        notes.deleteNotes(JSON.stringify(selectedIds))
        stopSelecting()
    }

    Rectangle { anchors.fill: parent; color: Theme.background }

    // A "página roxa": título e cabeçalhos do pivot sobre a cor de destaque.
    HeaderBand { height: 100; title: "" }

    // Com a seleção aberta, Voltar só sai da seleção.
    Item {
        id: backTrap
        Keys.onBackPressed: (e) => { page.stopSelecting(); e.accepted = true }
        Keys.onEscapePressed: (e) => { page.stopSelecting(); e.accepted = true }
    }

    Pivot {
        id: pivot
        anchors { left: parent.left; right: parent.right; top: parent.top; bottom: parent.bottom; bottomMargin: 64.8 }
        title: "Notas"
        // Sobre a faixa na cor de destaque: branco nos dois temas.
        titleColor: "#ffffff"
        headerColor: "#ffffff"
        headerDimColor: "#80ffffff"

        PivotItem {
            header: "recentes"
            NoteList {
                anchors.fill: parent
                anchors.topMargin: Theme.margin
                anchors.leftMargin: Theme.pageMargin
                anchors.rightMargin: Theme.pageMargin
                rows: page.recent
                selecting: page.selecting
                selected: page.selected
                onPicked: (id) => page.pick(id)
            }
            Label {
                visible: page.recent.length === 0
                x: Theme.pageMargin
                y: Theme.margin
                width: parent.width - Theme.pageMargin * 2
                text: "Nenhuma nota. Toque em nova para escrever a primeira."
                textStyle: "subtle"
            }
        }

        PivotItem {
            header: "blocos"
            ListView {
                anchors.fill: parent
                anchors.topMargin: Theme.margin
                anchors.leftMargin: Theme.pageMargin
                anchors.rightMargin: Theme.pageMargin
                clip: true
                spacing: Theme.margin
                model: page.sections
                delegate: ListItem {
                    required property var modelData
                    width: ListView.view.width
                    icon: "notebook"
                    title: modelData.name
                    subtitle: modelData.count === 1 ? "1 nota" : modelData.count + " notas"
                    onClicked: page.openSection(modelData.name)
                }
            }
            Label {
                visible: page.sections.length === 0
                x: Theme.pageMargin
                y: Theme.margin
                width: parent.width - Theme.pageMargin * 2
                text: "Os blocos de anotações aparecem aqui."
                textStyle: "subtle"
            }
        }
    }

    AppBar {
        visible: !page.selecting
        buttons: [
            AppBarButton { icon: "add"; text: "nova"; onClicked: page.newNote("") },
            AppBarButton { icon: "search"; text: "localizar"; enabled: page.recent.length > 0; onClicked: page.openSearch() },
            AppBarButton { icon: "pin"; text: "fixar"; enabled: page.recent.length > 0; onClicked: page.startSelecting() }
        ]
        menuItems: [
            AppBarMenuItem { text: "novo bloco"; onTriggered: page.newSection() }
        ]
    }

    AppBar {
        visible: page.selecting
        buttons: [
            AppBarButton { icon: "pin"; text: "fixar"; enabled: page.selectedIds.length > 0; onClicked: page.pinSelected() },
            AppBarButton { icon: "delete"; text: "excluir"; enabled: page.selectedIds.length > 0; onClicked: confirm.show() }
        ]
    }

    MessageBox {
        id: confirm
        title: page.selectedIds.length === 1 ? "Excluir nota?" : "Excluir notas?"
        message: page.selectedIds.length === 1
                 ? "A nota selecionada será excluída."
                 : page.selectedIds.length + " notas serão excluídas."
        buttons: ["excluir", "cancelar"]
        onClosed: (i) => { if (i === 0) page.deleteSelected() }
    }
}
