import QtQuick
import Mosaic.Controls

// A faixa na cor de destaque no topo das telas (a página roxa do OneNote no
// telefone): o nome do app em versalete e, se houver, um cabeçalho grande.
// O texto fica branco sobre o destaque nos dois temas.
Rectangle {
    id: band

    property string title: "Notas"
    property string header

    width: parent ? parent.width : 0
    height: header.length > 0 ? headerText.y + headerText.height + Theme.margin : titleLabel.y + titleLabel.height + Theme.margin * 1.5
    color: Theme.accent

    Label {
        id: titleLabel
        x: Theme.pageMargin
        y: Theme.margin
        text: band.title
        textStyle: "title"
        color: "#ffffff"
    }

    Text {
        id: headerText
        visible: band.header.length > 0
        x: Theme.pageMargin - 2
        y: titleLabel.y + titleLabel.height - 6
        width: band.width - Theme.pageMargin * 2
        text: band.header
        elide: Text.ElideRight
        color: "#ffffff"
        font.family: Theme.fontFamily
        font.pixelSize: Theme.fontPivotHeader
        font.weight: Font.Light
    }
}
