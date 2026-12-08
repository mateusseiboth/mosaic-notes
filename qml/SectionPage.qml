import QtQuick
import Mosaic.Controls

// Um bloco de anotações: o nome grande na faixa de destaque e as notas
// dele. Barra: nova (já neste bloco), localizar e fixar na tela inicial.
Page {
    id: page

    property var notes
    property string section

    // Relida quando as notas mudam (depois de editar ou excluir).
    readonly property var rows: {
        if (!notes) return []
        notes.recentJson
        return JSON.parse(notes.sectionNotes(section))
    }

    Rectangle { anchors.fill: parent; color: Theme.background }

    HeaderBand { id: band; header: page.section.toLowerCase() }

    NoteList {
        anchors { top: band.bottom; topMargin: Theme.margin * 1.5; left: parent.left; right: parent.right; bottom: parent.bottom; bottomMargin: 64.8 }
        anchors.leftMargin: Theme.pageMargin
        anchors.rightMargin: Theme.pageMargin
        rows: page.rows
        showSection: false
        onPicked: (id) => page.stack.push(Qt.resolvedUrl("NotePage.qml"), { notes: page.notes, noteId: id })
    }

    Label {
        visible: page.rows.length === 0
        anchors { top: band.bottom; topMargin: Theme.margin * 1.5; left: parent.left; right: parent.right; leftMargin: Theme.pageMargin; rightMargin: Theme.pageMargin }
        text: "Nenhuma nota neste bloco. Toque em nova para escrever."
        textStyle: "subtle"
    }

    AppBar {
        buttons: [
            AppBarButton {
                icon: "add"; text: "nova"
                onClicked: page.stack.push(Qt.resolvedUrl("NotePage.qml"), { notes: page.notes, noteId: "", section: page.section })
            },
            AppBarButton {
                icon: "search"; text: "localizar"
                onClicked: page.stack.push(Qt.resolvedUrl("SearchPage.qml"), { notes: page.notes })
            },
            AppBarButton { icon: "pin"; text: "fixar"; enabled: page.rows.length > 0; onClicked: page.notes.pinSection(page.section) }
        ]
    }
}
