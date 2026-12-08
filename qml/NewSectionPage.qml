import QtQuick
import Mosaic.Controls

// Novo bloco de anotações: o nome, e em seguida a primeira nota dele (um
// bloco existe enquanto tiver notas).
Page {
    id: page

    property var notes
    readonly property string name: box.text.trim()

    function create() {
        if (name.length === 0) return
        Qt.inputMethod.hide()
        page.stack.replace(Qt.resolvedUrl("NotePage.qml"), { notes: page.notes, noteId: "", section: name })
    }

    Rectangle { anchors.fill: parent; color: Theme.background }

    HeaderBand { id: band; header: "novo bloco" }

    TextBox {
        id: box
        anchors { top: band.bottom; topMargin: Theme.margin * 2; left: parent.left; right: parent.right; leftMargin: Theme.pageMargin; rightMargin: Theme.pageMargin }
        header: "nome do bloco"
        onAccepted: page.create()
        Component.onCompleted: forceActiveFocus()
    }

    Label {
        anchors { top: box.bottom; topMargin: Theme.margin; left: box.left; right: box.right }
        text: "Depois de criar, escreva a primeira nota do bloco."
        textStyle: "subtle"
    }

    AppBar {
        buttons: [
            AppBarButton { icon: "checkmark"; text: "criar"; enabled: page.name.length > 0; onClicked: page.create() },
            AppBarButton { icon: "dismiss"; text: "cancelar"; onClicked: page.stack.pop() }
        ]
    }
}
