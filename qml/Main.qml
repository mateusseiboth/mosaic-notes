import QtQuick
import QtQuick.Window
import Mosaic.Controls
import Mosaic.Notes

Window {
    id: win
    width: 432
    height: 960
    visible: true
    visibility: Qt.platform.pluginName === "eglfs" ? Window.FullScreen : Window.Windowed
    color: Theme.background
    title: "Notas"

    Notes { id: notes }

    // De volta à frente: alguém pode ter mexido nos arquivos das notas.
    Connections {
        target: Qt.application
        function onStateChanged() { if (Qt.application.state === Qt.ApplicationActive) notes.reload() }
    }

    PageStack {
        id: stack
        anchors.fill: parent
        anchors.topMargin: Qt.platform.pluginName === "wayland" ? 0 : 26
        Component.onCompleted: {
            push(Qt.resolvedUrl("HomePage.qml"), { notes: notes })
            win.openFromArguments()
        }
    }

    // Blocos fixados na tela inicial: `mosaic-notes --note <id>` abre a nota,
    // `mosaic-notes --section <nome>` abre o bloco de anotações.
    function argument(flag) {
        const args = Qt.application.arguments
        const i = args.indexOf(flag)
        return i >= 0 && i + 1 < args.length ? args[i + 1] : ""
    }
    function openFromArguments() {
        const home = stack.get(0)
        const note = argument("--note")
        const section = argument("--section")
        if (section) home.openSection(section)
        // Nota que já não existe (o bloco ficou na tela inicial): só a lista.
        if (note && JSON.parse(notes.loadNote(note)).id) home.openNote(note)
    }

    // Algo que o usuário pediu não deu certo (salvar, anexar, compartilhar…).
    MessageBox {
        id: failure
        z: 200
        buttons: ["ok"]
    }
    Connections {
        target: notes
        function onFailed(message) { failure.message = message; failure.show() }
    }

    // Development: `--screenshots=<dir>` walks through the main screens.
    Timer {
        readonly property string dir: {
            const a = Qt.application.arguments.find(s => s.startsWith("--screenshots="))
            return a ? a.split("=")[1] : ""
        }
        property int step: 0
        interval: 1300
        repeat: true
        running: dir.length > 0
        onTriggered: {
            const save = n => win.contentItem.grabToImage(r => r.saveToFile(dir + "/" + n + ".png"))
            const home = () => stack.get(0)
            const steps = [
                () => save("home"),
                () => home().pivot.goTo(1),
                () => save("sections"),
                () => { home().pivot.goTo(0); home().openSection("Casa") },
                () => save("section"),
                () => { stack.pop(); home().openNote("demo-compras") },
                () => save("note"),
                () => stack.currentItem.appBar.expanded = true,
                () => save("note-menu"),
                () => { stack.currentItem.appBar.expanded = false; stack.pop(); home().openNote("demo-condominio") },
                () => save("note-bullets"),
                () => { stack.pop(); home().newNote() },
                () => save("new"),
                // O editor de verdade: título, uma linha vira item, Enter, tarefa.
                () => {
                    const p = stack.currentItem
                    p.setTitle("Presentes de Natal")
                    p.setText(0, "Para a família, até dia 20.\nmãe\npai")
                    p.focusIndex = 0
                    p.focusCursor = 29
                    p.toggleList("bullet")
                },
                () => {
                    const p = stack.currentItem
                    p.applyEdit("bullet", 2, 1)
                    p.applyEdit("split", 2, 3)
                    p.setText(3, "Júlia")
                    p.focusIndex = -1
                    p.toggleList("task")
                    p.setText(4, "embrulhar tudo no sábado")
                    p.setBlocks(p.doc)
                },
                () => save("editing"),
                () => { stack.pop(); home().openSearch() },
                () => stack.currentItem.search("orcamento"),
                () => save("search"),
                () => { stack.pop(); home().startSelecting(); home().toggle("demo-compras"); home().toggle("demo-livros") },
                () => save("select"),
            ]
            if (step < steps.length) steps[step]()
            else Qt.quit()
            step++
        }
    }
}
