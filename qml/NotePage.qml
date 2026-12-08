import QtQuick
import QtQuick.Controls.Basic as C
import Mosaic.Controls

// A nota aberta: o bloco na faixa de destaque, o título grande, a data e o
// corpo em blocos editáveis (texto, lista com marcadores, tarefas, fotos).
// Salva sozinha pouco depois de cada mudança e ao sair. Barra: lista,
// tarefa, foto; no menu, fixar na tela inicial, compartilhar e excluir.
Page {
    id: page

    property var notes
    property string noteId
    property string section
    property alias appBar: bar

    // Os blocos em edição. O texto digitado muda o objeto no lugar (sem
    // recriar a lista); edições de estrutura trocam a lista inteira.
    property var doc: []
    property string title
    property real updated: 0
    property bool dirty: false

    // Onde o cursor está, para os botões da barra (-1: em lugar nenhum).
    property int focusIndex: -1
    property int focusCursor: 0

    readonly property string sectionName: section || (notes ? notes.defaultSection : "")

    function load() {
        const note = noteId ? JSON.parse(notes.loadNote(noteId)) : {}
        section = note.section || section
        title = note.title || ""
        titleEdit.text = title
        updated = note.updated || Date.now() / 1000
        setBlocks(note.blocks || [{ kind: "text", text: "" }])
        if (!noteId) Qt.callLater(() => titleEdit.forceActiveFocus())
    }

    function setTitle(text) { titleEdit.text = text }

    function setBlocks(blocks) {
        doc = blocks
        // Cópia: o Repeater não pode ver as mudanças feitas no `doc`.
        repeater.model = JSON.parse(JSON.stringify(blocks))
    }

    function touch() {
        dirty = true
        saveTimer.restart()
    }

    function save() {
        if (!dirty || !notes) return
        dirty = false
        saveTimer.stop()
        noteId = notes.saveNote(JSON.stringify({ id: noteId, section: section, title: title, blocks: doc }))
        updated = Date.now() / 1000
    }

    // ---- Chamados pelos blocos
    function setText(index, text) {
        if (!doc[index]) return
        doc[index].text = text
        touch()
    }
    function setChecked(index, checked) {
        if (!doc[index]) return
        doc[index].checked = checked
        touch()
    }
    function track(index, cursor, item, rect) {
        focusIndex = index
        focusCursor = cursor
        ensureVisible(item, rect)
    }
    // Pede ao Rust a edição de estrutura; `false` se não havia o que fazer.
    function applyEdit(op, index, cursor, arg) {
        const json = notes.editBlocks(JSON.stringify(doc), op, index, cursor, arg || "")
        if (!json) return false
        const edit = JSON.parse(json)
        setBlocks(edit.blocks)
        touch()
        Qt.callLater(() => focusBlock(edit.focus, edit.cursor))
        return true
    }
    function focusBlock(index, cursor) {
        const item = repeater.itemAt(index)
        if (item) item.focusAt(cursor)
    }
    function askRemoveImage(index) {
        removeImage.index = index
        removeImage.show()
    }

    // ---- Barra
    function toggleList(kind) { applyEdit(kind, focusIndex, focusCursor) }
    function pickPhoto() {
        page.stack.push(Qt.resolvedUrl("PhotoPage.qml"), { notes: page.notes, pick: path => page.addPhoto(path) })
    }
    function addPhoto(path) {
        const relative = notes.attachImage(path)
        if (relative) applyEdit("image", focusIndex, focusCursor, relative)
    }
    function pin() {
        save()
        if (noteId) notes.pinNotes(JSON.stringify([noteId]))
    }
    function share() {
        save()
        if (noteId) notes.shareNote(noteId)
    }
    function remove() {
        dirty = false
        saveTimer.stop()
        if (noteId) notes.deleteNotes(JSON.stringify([noteId]))
        noteId = ""
        page.stack.pop()
    }

    // Mantém o cursor à vista enquanto se digita.
    function ensureVisible(item, rect) {
        const top = item.mapToItem(body, rect.x, rect.y).y - Theme.margin
        const bottom = top + rect.height + Theme.margin * 2
        if (top < flick.contentY) flick.contentY = Math.max(0, top)
        else if (bottom > flick.contentY + flick.height) flick.contentY = bottom - flick.height
    }

    // "domingo, 7 de dezembro de 2026  14:30"
    function formatUpdated(secs) {
        const when = new Date(secs * 1000)
        return when.toLocaleDateString(Qt.locale("pt_BR"), "dddd, d 'de' MMMM 'de' yyyy") + "   " + Qt.formatTime(when, "HH:mm")
    }

    Component.onCompleted: load()
    C.StackView.onRemoved: save()
    Component.onDestruction: save()

    Timer {
        id: saveTimer
        interval: 1500
        onTriggered: page.save()
    }

    Rectangle { anchors.fill: parent; color: Theme.background }

    HeaderBand { id: band; title: page.sectionName }

    Flickable {
        id: flick
        anchors { top: band.bottom; left: parent.left; right: parent.right; bottom: parent.bottom; bottomMargin: 64.8 }
        contentHeight: body.height + 240
        clip: true
        boundsBehavior: Flickable.StopAtBounds

        // Tocar abaixo do texto continua a escrever no fim.
        MouseArea {
            width: flick.width
            height: Math.max(flick.contentHeight, flick.height)
            onClicked: page.focusBlock(page.doc.length - 1, 1e6)
        }

        Column {
            id: body
            x: Theme.pageMargin
            width: flick.width - Theme.pageMargin * 2

            Item { width: 1; height: Theme.margin * 1.5 }

            TextEdit {
                id: titleEdit
                width: parent.width
                wrapMode: TextEdit.Wrap
                selectByMouse: false
                color: Theme.foreground
                selectionColor: Theme.accent
                font.family: Theme.fontFamily
                font.pixelSize: Theme.fontExtraLarge
                font.weight: Font.Light
                onTextChanged: if (text !== page.title) { page.title = text; page.touch() }
                onActiveFocusChanged: if (activeFocus) page.focusIndex = -1
                // O título é uma linha só: Enter desce para o texto.
                Keys.onReturnPressed: page.focusBlock(0, 0)
                Keys.onEnterPressed: page.focusBlock(0, 0)

                Text {
                    anchors.fill: parent
                    visible: titleEdit.length === 0
                    text: "título"
                    color: Theme.disabled
                    font: titleEdit.font
                }
            }

            Text {
                width: parent.width
                text: page.formatUpdated(page.updated)
                elide: Text.ElideRight
                color: Theme.subtle
                font.family: Theme.fontFamily
                font.pixelSize: Theme.fontSmall
            }

            Item { width: 1; height: Theme.margin * 2 }

            Repeater {
                id: repeater
                delegate: BlockItem {
                    required property var modelData
                    required property int index
                    // Not `body.width` by id inside a delegate chain: use the parent.
                    width: parent ? parent.width : 0
                    host: page
                    kind: modelData.kind
                    text: modelData.text || ""
                    checked: !!modelData.checked
                    url: modelData.url || ""
                    blockIndex: index
                    placeholder: index === 0 && page.doc.length === 1 ? "toque para escrever" : ""
                }
            }
        }
    }

    AppBar {
        id: bar
        buttons: [
            AppBarButton { icon: "text_bullet_list_ltr"; text: "lista"; onClicked: page.toggleList("bullet") },
            AppBarButton { icon: "task_list_ltr"; text: "tarefas"; onClicked: page.toggleList("task") },
            AppBarButton { icon: "image"; text: "foto"; onClicked: page.pickPhoto() }
        ]
        menuItems: [
            AppBarMenuItem { text: "fixar na tela inicial"; onTriggered: page.pin() },
            AppBarMenuItem { text: "compartilhar"; onTriggered: page.share() },
            AppBarMenuItem { text: "excluir"; onTriggered: confirm.show() }
        ]
    }

    MessageBox {
        id: confirm
        title: "Excluir nota?"
        message: "Esta nota será excluída."
        buttons: ["excluir", "cancelar"]
        onClosed: (i) => { if (i === 0) page.remove() }
    }

    MessageBox {
        id: removeImage
        property int index: -1
        title: "Remover foto?"
        message: "A foto sai da nota."
        buttons: ["remover", "cancelar"]
        onClosed: (i) => { if (i === 0) page.applyEdit("remove", index, 0) }
    }
}
