import QtQuick
import Mosaic.Controls

// Um bloco da nota: texto, item com marcador, tarefa com caixa de seleção
// ou foto. O texto digitado e a caixa marcada vão direto para a página
// (`host`); Enter num item e Backspace no começo pedem à página uma edição
// de estrutura, que o Rust calcula.
Item {
    id: block

    property var host
    property int blockIndex: -1
    property string kind: "text"
    property string text
    property bool checked: false
    property string url
    property string placeholder

    readonly property bool isList: kind === "bullet" || kind === "task"
    readonly property bool isImage: kind === "image"
    readonly property real lineHeight: metrics.height

    height: isImage ? photo.height + Theme.margin * 1.5 : editor.contentHeight + (isList ? 8 : 12)

    function focusAt(pos) {
        if (isImage) return
        editor.forceActiveFocus()
        editor.cursorPosition = Math.max(0, Math.min(pos, editor.length))
    }

    FontMetrics {
        id: metrics
        font: editor.font
    }

    // Marcador da lista.
    Text {
        visible: block.kind === "bullet"
        x: 6
        y: editor.y
        text: "•"
        color: Theme.foreground
        font: editor.font
    }

    // Caixa da tarefa, como a CheckBox do telefone, do tamanho da linha.
    Rectangle {
        id: box
        visible: block.kind === "task"
        width: 23
        height: 23
        x: 1
        y: editor.y + (block.lineHeight - height) / 2
        color: boxArea.pressed ? Theme.accent : "transparent"
        border.color: Theme.foreground
        border.width: 2.2
        Icon {
            anchors.centerIn: parent
            name: "checkmark"
            size: 18
            visible: block.checked
        }
        MouseArea {
            id: boxArea
            anchors.fill: parent
            anchors.margins: -10
            onClicked: {
                block.checked = !block.checked
                block.host.setChecked(block.blockIndex, block.checked)
            }
        }
    }

    TextEdit {
        id: editor
        visible: !block.isImage
        x: block.isList ? 36 : 0
        y: block.isList ? 2 : 4
        width: block.width - x
        text: block.text
        wrapMode: TextEdit.Wrap
        selectByMouse: false
        color: block.kind === "task" && block.checked ? Theme.subtle : Theme.foreground
        selectionColor: Theme.accent
        selectedTextColor: Theme.foreground
        font.family: Theme.fontFamily
        font.pixelSize: Theme.fontMedium

        onTextChanged: if (text !== block.text) block.host.setText(block.blockIndex, text)
        onCursorPositionChanged: if (activeFocus) block.host.track(block.blockIndex, cursorPosition, editor, cursorRectangle)
        onActiveFocusChanged: if (activeFocus) block.host.track(block.blockIndex, cursorPosition, editor, cursorRectangle)

        // Enter num item abre o próximo item (ou encerra a lista se vazio);
        // no texto é uma quebra de linha comum.
        Keys.onReturnPressed: (e) => { e.accepted = block.isList && block.host.applyEdit("split", block.blockIndex, cursorPosition) }
        Keys.onEnterPressed: (e) => { e.accepted = block.isList && block.host.applyEdit("split", block.blockIndex, cursorPosition) }
        // Backspace no começo junta com o bloco de cima.
        Keys.onPressed: (e) => {
            const atStart = e.key === Qt.Key_Backspace && cursorPosition === 0 && selectedText.length === 0
            e.accepted = atStart && block.host.applyEdit("join", block.blockIndex, 0)
        }

        Text {
            anchors.fill: parent
            visible: editor.length === 0 && block.placeholder.length > 0
            text: block.placeholder
            color: Theme.disabled
            font: editor.font
        }
    }

    // Foto anexada. Tocar e segurar oferece remover.
    Rectangle {
        id: photo
        visible: block.isImage
        width: block.width
        height: image.status === Image.Ready && image.implicitWidth > 0
                ? Math.min(420, width * image.implicitHeight / image.implicitWidth)
                : 160
        y: Theme.margin * 0.75
        color: image.status === Image.Ready ? "transparent" : Theme.chrome

        Image {
            id: image
            anchors.fill: parent
            source: block.isImage ? block.url : ""
            sourceSize.width: 864
            fillMode: Image.PreserveAspectFit
            horizontalAlignment: Image.AlignLeft
            asynchronous: true
        }
        Icon {
            anchors.centerIn: parent
            visible: image.status !== Image.Ready
            name: "image"
            size: 40
            color: Theme.subtle
        }
        MouseArea {
            anchors.fill: parent
            onPressAndHold: block.host.askRemoveImage(block.blockIndex)
        }
    }
}
