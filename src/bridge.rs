//! `Notes` QML element: as listas da tela como JSON e as ações (salvar,
//! excluir, fixar, compartilhar, anexar foto, edições de estrutura).

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;

        include!("app_id.h");
        fn set_desktop_file_name(name: &QString);
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        /// "recentes": [{id, title, snippet, section, updated}].
        #[qproperty(QString, recent_json)]
        /// "blocos": [{name, count, updated}].
        #[qproperty(QString, sections_json)]
        #[qproperty(bool, demo)]
        /// O bloco das notas sem bloco ("Notas rápidas").
        #[qproperty(QString, default_section)]
        type Notes = super::NotesRust;

        /// As notas de um bloco, no formato de `recent_json`.
        #[qinvokable]
        fn section_notes(self: &Notes, section: &QString) -> QString;

        /// Notas que casam com a busca (sem acento), mais nova primeiro.
        #[qinvokable]
        fn find(self: &Notes, query: &QString) -> QString;

        /// A nota para a edição: {id, title, section, created, updated,
        /// blocks: [{kind, text, checked, path, url}]}; "{}" se não existir.
        #[qinvokable]
        fn load_note(self: &Notes, id: &QString) -> QString;

        /// Salva o rascunho {id, section, title, blocks}; devolve o id (""
        /// se a nota ficou vazia e não existe mais).
        #[qinvokable]
        fn save_note(self: Pin<&mut Notes>, draft: &QString) -> QString;

        /// `ids`: lista JSON de ids.
        #[qinvokable]
        fn delete_notes(self: Pin<&mut Notes>, ids: &QString);

        /// Fixa as notas na tela inicial (`ids`: lista JSON de ids).
        #[qinvokable]
        fn pin_notes(self: Pin<&mut Notes>, ids: &QString);

        /// Fixa um bloco de anotações na tela inicial.
        #[qinvokable]
        fn pin_section(self: Pin<&mut Notes>, name: &QString);

        /// Email (xdg-email) com a nota em texto e as fotos anexadas.
        #[qinvokable]
        fn share_note(self: Pin<&mut Notes>, id: &QString);

        /// Edição de estrutura: `op` é "split" (Enter num item), "join"
        /// (Backspace no começo), "bullet" / "task" (botões da barra) ou
        /// "image" (`arg`: caminho da foto). `index` -1: sem cursor.
        /// Devolve {blocks, focus, cursor} ou "" se nada mudou.
        #[qinvokable]
        fn edit_blocks(self: &Notes, blocks: &QString, op: &QString, index: i32, cursor: i32, arg: &QString) -> QString;

        /// Copia a foto para os anexos; devolve o caminho para o Markdown
        /// ("" e `failed` se não deu).
        #[qinvokable]
        fn attach_image(self: Pin<&mut Notes>, path: &QString) -> QString;

        /// Fotos da pasta Imagens: [{path, url}], mais novas primeiro.
        #[qinvokable]
        fn list_pictures(self: &Notes) -> QString;

        /// Relê a pasta das notas (o app voltou para a frente).
        #[qinvokable]
        fn reload(self: Pin<&mut Notes>);

        /// Algo que o usuário pediu não deu certo; `message` vai para a tela.
        #[qsignal]
        fn failed(self: Pin<&mut Notes>, message: &QString);
    }

    impl cxx_qt::Initialize for Notes {}
}

use core::pin::Pin;
use std::path::Path;
use std::process::Command;

use cxx_qt::CxxQtType;
use cxx_qt_lib::QString;
use serde::Serialize;
use serde_json::{Value, json};

use crate::blocks::Block;
use crate::draft::{SaveAction, apply_draft, parse_draft};
use crate::edit::{Edit, ListKind, ensure_editable, insert_image, join_back, remove_block, split_item, toggle_list};
use crate::listing::{build_recent_rows, build_section_notes, build_section_rows};
use crate::note::{DEFAULT_SECTION, Note};
use crate::pin::{build_note_pin, build_pin_name, build_section_pin, pins_dir, write_pin};
use crate::search::SearchIndex;
use crate::share::{Launch, build_share};
use crate::store::{self, Store};

const SAVE_FAILED: &str = "Não foi possível salvar a nota.";
const DELETE_FAILED: &str = "Não foi possível excluir a nota.";
const ATTACH_FAILED: &str = "Não foi possível anexar a foto.";
const PIN_FAILED: &str = "Não foi possível fixar na tela inicial.";

#[derive(Default)]
pub struct NotesRust {
    recent_json: QString,
    sections_json: QString,
    demo: bool,
    default_section: QString,
    store: Store,
    index: SearchIndex,
}

fn to_json<T: Serialize + ?Sized>(value: &T) -> String {
    serde_json::to_string(value).unwrap_or_else(|_| "[]".to_string())
}

fn qstring(text: &str) -> QString {
    QString::from(text)
}

/// -1 (ou qualquer negativo) vira `None`.
fn optional_index(index: i32) -> Option<usize> {
    usize::try_from(index).ok()
}

/// Um bloco como a tela recebe: com a URL da imagem.
fn block_view(store: &Store, block: &Block) -> Value {
    let mut value = serde_json::to_value(block).unwrap_or(Value::Null);
    if let (Block::Image { path }, Value::Object(map)) = (block, &mut value) {
        map.insert("url".into(), Value::String(store.image_url(path)));
    }
    value
}

fn blocks_view(store: &Store, blocks: &[Block]) -> Vec<Value> {
    blocks.iter().map(|b| block_view(store, b)).collect()
}

fn note_view(store: &Store, note: &Note) -> Value {
    json!({
        "id": note.id,
        "title": note.title,
        "section": note.section,
        "created": note.created,
        "updated": note.updated,
        "blocks": blocks_view(store, &ensure_editable(note.blocks.clone())),
    })
}

/// A edição pedida pela tela. `None`: nada a fazer.
fn run_edit(blocks: &[Block], op: &str, index: Option<usize>, cursor: usize, arg: &str) -> Option<Edit> {
    match (op, index) {
        ("split", Some(i)) => Some(split_item(blocks, i, cursor)),
        ("join", Some(i)) => join_back(blocks, i),
        ("remove", Some(i)) => remove_block(blocks, i),
        ("image", _) => Some(insert_image(blocks, index, cursor, arg)),
        (kind, _) => ListKind::parse(kind).map(|k| toggle_list(blocks, index, cursor, k)),
    }
}

impl cxx_qt::Initialize for qobject::Notes {
    fn initialize(mut self: Pin<&mut Self>) {
        let demo = std::env::var("MOSAIC_NOTES_DEMO").as_deref() == Ok("1");
        self.as_mut().rust_mut().store = Store::open(demo);
        self.as_mut().set_demo(demo);
        self.as_mut().set_default_section(qstring(DEFAULT_SECTION));
        self.as_mut().publish();
        self.write_tile();
    }
}

impl qobject::Notes {
    fn publish(mut self: Pin<&mut Self>) {
        let notes = &self.store.notes;
        let recent = to_json(&build_recent_rows(notes));
        let sections = to_json(&build_section_rows(notes));
        let index = SearchIndex::build(notes);
        self.as_mut().rust_mut().index = index;
        self.as_mut().set_recent_json(qstring(&recent));
        self.as_mut().set_sections_json(qstring(&sections));
    }

    fn write_tile(&self) {
        if let Err(e) = self.store.write_tile() {
            eprintln!("mosaic-notes: notes-tile.json: {e}");
        }
    }

    /// Avisa a tela e deixa o detalhe no log.
    fn fail(mut self: Pin<&mut Self>, message: &str, detail: impl std::fmt::Display) {
        eprintln!("mosaic-notes: {detail}");
        self.as_mut().failed(&qstring(message));
    }

    fn find_note(&self, id: &str) -> Option<&Note> {
        self.store.notes.iter().find(|n| n.id == id)
    }

    fn section_notes(&self, section: &QString) -> QString {
        qstring(&to_json(&build_section_notes(&self.store.notes, &section.to_string())))
    }

    fn find(&self, query: &QString) -> QString {
        let found = self.index.find(&self.store.notes, &query.to_string());
        qstring(&to_json(&build_recent_rows(found)))
    }

    fn load_note(&self, id: &QString) -> QString {
        let Some(note) = self.find_note(&id.to_string()) else {
            return qstring("{}");
        };
        qstring(&note_view(&self.store, note).to_string())
    }

    fn save_note(mut self: Pin<&mut Self>, draft: &QString) -> QString {
        let Some(draft) = parse_draft(&draft.to_string()) else {
            return QString::default();
        };
        let id = draft.id.clone();
        let existing = self.find_note(&id).cloned();
        let store = &self.store;
        let new_id = || store::build_note_id(store::now(), |id| store.notes.iter().any(|n| n.id == id));
        match apply_draft(draft, existing.as_ref(), store::now(), new_id) {
            SaveAction::Nothing => qstring(&id),
            SaveAction::Delete(id) => {
                self.as_mut().remove_notes(&[id]);
                QString::default()
            }
            SaveAction::Write(note) => self.write_note(note),
        }
    }

    /// Grava a nota e devolve o id ("" se não deu).
    fn write_note(mut self: Pin<&mut Self>, note: Note) -> QString {
        if let Err(e) = self.store.save(&note) {
            self.as_mut().fail(SAVE_FAILED, format!("{}: {e}", note.id));
            return QString::default();
        }
        let id = note.id.clone();
        {
            let mut r = self.as_mut().rust_mut();
            let notes = &mut r.store.notes;
            notes.retain(|n| n.id != id);
            notes.push(note);
        }
        self.as_mut().publish();
        self.write_tile();
        qstring(&id)
    }

    fn remove_notes(mut self: Pin<&mut Self>, ids: &[String]) {
        let failures: Vec<String> =
            ids.iter().filter_map(|id| self.store.delete(id).err().map(|e| format!("{id}: {e}"))).collect();
        self.as_mut().rust_mut().store.notes.retain(|n| !ids.contains(&n.id));
        self.as_mut().publish();
        self.write_tile();
        if let Some(detail) = failures.first() {
            self.as_mut().fail(DELETE_FAILED, detail);
        }
    }

    fn delete_notes(self: Pin<&mut Self>, ids: &QString) {
        let ids: Vec<String> = serde_json::from_str(&ids.to_string()).unwrap_or_default();
        if ids.is_empty() {
            return;
        }
        self.remove_notes(&ids);
    }

    /// Deixa os pedidos para o shell. No modo demo nada é gravado.
    fn request_pins(mut self: Pin<&mut Self>, pins: Vec<(String, Value)>) {
        if self.store.is_demo() {
            return;
        }
        let dir = pins_dir();
        let failure = pins.iter().find_map(|(name, pin)| write_pin(&dir, name, pin).err().map(|e| format!("{name}: {e}")));
        if let Some(detail) = failure {
            self.as_mut().fail(PIN_FAILED, detail);
        }
    }

    fn pin_notes(self: Pin<&mut Self>, ids: &QString) {
        let ids: Vec<String> = serde_json::from_str(&ids.to_string()).unwrap_or_default();
        let icon = crate::icon_url("note");
        let pins = self
            .store
            .notes
            .iter()
            .filter(|n| ids.contains(&n.id))
            .map(|n| (build_pin_name("note", &n.id), build_note_pin(n, &icon)))
            .collect();
        self.request_pins(pins);
    }

    fn pin_section(self: Pin<&mut Self>, name: &QString) {
        let name = name.to_string();
        let count = self.store.notes.iter().filter(|n| n.section == name).count();
        let pin = build_section_pin(&name, count, &crate::icon_url("notebook"));
        self.request_pins(vec![(build_pin_name("section", &name), pin)]);
    }

    /// Abre o outro programa sem esperar por ele; o processo é recolhido
    /// numa thread.
    fn run(mut self: Pin<&mut Self>, launch: Launch) {
        match Command::new(launch.program).args(&launch.args).spawn() {
            Ok(mut child) => {
                std::thread::spawn(move || {
                    let _ = child.wait();
                });
            }
            Err(e) => self.as_mut().fail(launch.failure, format!("{}: {e}", launch.program)),
        }
    }

    fn share_note(self: Pin<&mut Self>, id: &QString) {
        let Some(launch) = self.find_note(&id.to_string()).map(|n| build_share(n, self.store.dir())) else {
            return;
        };
        self.run(launch);
    }

    fn edit_blocks(&self, blocks: &QString, op: &QString, index: i32, cursor: i32, arg: &QString) -> QString {
        let blocks: Vec<Block> = serde_json::from_str(&blocks.to_string()).unwrap_or_default();
        let cursor = usize::try_from(cursor).unwrap_or(0);
        let Some(edit) = run_edit(&blocks, &op.to_string(), optional_index(index), cursor, &arg.to_string()) else {
            return QString::default();
        };
        let view = json!({ "blocks": blocks_view(&self.store, &edit.blocks), "focus": edit.focus, "cursor": edit.cursor });
        qstring(&view.to_string())
    }

    fn attach_image(mut self: Pin<&mut Self>, path: &QString) -> QString {
        let source = path.to_string();
        let source = source.strip_prefix("file://").unwrap_or(&source).to_string();
        match self.store.attach(Path::new(&source)) {
            Ok(relative) => qstring(&relative),
            Err(e) => {
                self.as_mut().fail(ATTACH_FAILED, format!("{source}: {e}"));
                QString::default()
            }
        }
    }

    fn list_pictures(&self) -> QString {
        let pictures: Vec<Value> = store::list_pictures(&store::pictures_dir())
            .iter()
            .map(|p| json!({ "path": p.to_string_lossy(), "url": format!("file://{}", p.display()) }))
            .collect();
        qstring(&to_json(&pictures))
    }

    fn reload(mut self: Pin<&mut Self>) {
        if self.store.is_demo() {
            return;
        }
        self.as_mut().rust_mut().store.reload();
        self.as_mut().publish();
        self.write_tile();
    }
}
