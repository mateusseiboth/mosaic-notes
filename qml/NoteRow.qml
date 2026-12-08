import QtQuick
import Mosaic.Controls

// Uma nota numa lista: o título, um trecho do texto e, embaixo, o bloco
// (na cor de destaque) e quando foi alterada. No modo de seleção aparece a caixa de seleção à esquerda.
Tilt {
    id: row

    property var note: ({})
    property bool showSection: true
    property bool selecting: false
    property bool checked: false

    height: lines.implicitHeight + 22

    // "14:30" hoje, "ontem", o dia da semana nesta semana, senão a data.
    function formatWhen(secs) {
        const when = new Date(secs * 1000)
        const startOf = d => new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime()
        const days = Math.round((startOf(new Date()) - startOf(when)) / 86400000)
        if (days === 0) return Qt.formatTime(when, "HH:mm")
        if (days === 1) return "ontem"
        if (days > 1 && days < 7) return when.toLocaleDateString(Qt.locale("pt_BR"), "dddd")
        return Qt.formatDate(when, "dd/MM/yyyy")
    }

    // Mesmo desenho da CheckBox dos controles; o toque é da linha inteira.
    Rectangle {
        id: box
        visible: row.selecting
        width: row.selecting ? 29 : 0
        height: 29
        y: 8
        color: row.pressed ? Theme.accent : "transparent"
        border.color: Theme.foreground
        border.width: 2.7
        Icon {
            anchors.centerIn: parent
            name: "checkmark"
            size: 22
            visible: row.checked
        }
    }

    Column {
        id: lines
        anchors.left: box.right
        anchors.leftMargin: row.selecting ? 14 : 0
        anchors.right: parent.right
        y: 4
        spacing: 0

        Text {
            width: parent.width
            text: row.note.title || ""
            elide: Text.ElideRight
            color: Theme.foreground
            font.family: Theme.fontFamily
            font.pixelSize: Theme.fontMediumLarge
        }
        Text {
            width: parent.width
            visible: text.length > 0
            text: row.note.snippet || ""
            wrapMode: Text.Wrap
            maximumLineCount: 2
            elide: Text.ElideRight
            color: Theme.subtle
            font.family: Theme.fontFamily
            font.pixelSize: Theme.fontSmall
        }
        Row {
            spacing: Theme.margin
            Text {
                visible: row.showSection
                text: (row.note.section || "").toLowerCase()
                color: Theme.accent
                font.family: Theme.fontFamily
                font.pixelSize: Theme.fontSmall
            }
            Text {
                text: row.note.updated ? row.formatWhen(row.note.updated) : ""
                color: Theme.subtle
                font.family: Theme.fontFamily
                font.pixelSize: Theme.fontSmall
            }
        }
    }
}
