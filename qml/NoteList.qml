import QtQuick
import Mosaic.Controls

// Uma lista de notas; com `selecting`, os toques marcam em vez de abrir.
ListView {
    id: list

    property var rows: []
    property bool showSection: true
    property bool selecting: false
    // id → true para as marcadas.
    property var selected: ({})
    signal picked(string id)

    clip: true
    model: rows
    spacing: 2
    delegate: NoteRow {
        required property var modelData
        width: ListView.view.width
        note: modelData
        showSection: list.showSection
        selecting: list.selecting
        checked: !!list.selected[modelData.id]
        onClicked: list.picked(modelData.id)
    }
    footer: Item { width: 1; height: Theme.margin * 2 }
}
