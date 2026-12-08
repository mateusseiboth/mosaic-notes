import QtQuick
import Mosaic.Controls

// Localizar: a caixa no topo e as notas que casam, sem diferenciar acentos
// nem maiúsculas, no título, no bloco e no texto.
Page {
    id: page

    property var notes
    property string query: ""

    readonly property var results: {
        if (!notes || query.trim().length === 0) return []
        notes.recentJson
        return JSON.parse(notes.find(query))
    }

    function search(text) { box.text = text }

    Rectangle { anchors.fill: parent; color: Theme.background }

    HeaderBand { id: band }

    TextBox {
        id: box
        anchors { top: band.bottom; topMargin: Theme.margin * 1.5; left: parent.left; right: parent.right; leftMargin: Theme.pageMargin; rightMargin: Theme.pageMargin }
        placeholder: "localizar"
        onTextChanged: page.query = text
        Component.onCompleted: forceActiveFocus()
    }

    Label {
        visible: page.query.trim().length > 0 && page.results.length === 0
        anchors { top: box.bottom; topMargin: Theme.margin; left: box.left; right: box.right }
        text: "Nenhuma nota encontrada."
        textStyle: "subtle"
    }

    NoteList {
        anchors { top: box.bottom; topMargin: Theme.margin; left: box.left; right: box.right; bottom: parent.bottom }
        rows: page.results
        onPicked: (id) => {
            Qt.inputMethod.hide()
            page.stack.push(Qt.resolvedUrl("NotePage.qml"), { notes: page.notes, noteId: id })
        }
    }
}
