import QtQuick
import Mosaic.Controls

// Escolher foto: as imagens da pasta Imagens em grade, mais novas primeiro,
// como o seletor de fotos do telefone. Tocar numa foto anexa e volta.
Page {
    id: page

    property var notes
    // Recebe o caminho da foto escolhida.
    property var pick: path => {}

    readonly property var pictures: notes ? JSON.parse(notes.listPictures()) : []
    readonly property int columns: 4
    readonly property real gap: 4

    Rectangle { anchors.fill: parent; color: Theme.background }

    HeaderBand { id: band; title: "Escolher foto"; header: "imagens" }

    GridView {
        id: grid
        anchors { top: band.bottom; topMargin: Theme.margin * 1.5; left: parent.left; right: parent.right; bottom: parent.bottom }
        anchors.leftMargin: Theme.pageMargin - page.gap / 2
        anchors.rightMargin: Theme.pageMargin - page.gap / 2
        clip: true
        cellWidth: width / page.columns
        cellHeight: cellWidth
        model: page.pictures
        delegate: Tilt {
            required property var modelData
            width: grid.cellWidth
            height: grid.cellHeight
            onClicked: {
                page.pick(modelData.path)
                page.stack.pop()
            }
            Rectangle {
                anchors.fill: parent
                anchors.margins: page.gap / 2
                color: Theme.chrome
                Image {
                    anchors.fill: parent
                    source: modelData.url
                    sourceSize: Qt.size(220, 220)
                    fillMode: Image.PreserveAspectCrop
                    asynchronous: true
                    clip: true
                }
            }
        }
    }

    Label {
        visible: page.pictures.length === 0
        anchors { top: band.bottom; topMargin: Theme.margin * 1.5; left: parent.left; right: parent.right; leftMargin: Theme.pageMargin; rightMargin: Theme.pageMargin }
        text: "Nenhuma foto na pasta Imagens."
        textStyle: "subtle"
    }
}
