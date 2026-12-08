//! "fixar": um bloco na tela inicial, como no telefone. O app deixa um
//! pedido em `~/.cache/mosaic/pins/<nome>.json` (`{"title", "icon", "exec",
//! "back"}`, contrato do mosaic-shell); o shell cria o bloco e apaga o
//! pedido. Tocar no bloco roda `exec` com `/bin/sh -c`:
//!
//! - nota: `mosaic-notes --note <id>`
//! - bloco de anotações: `mosaic-notes --section '<nome>'`

use std::io;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::note::{Note, build_note_snippet, display_title};
use crate::store::{slug, write_atomic};

/// O texto entre aspas simples para o `/bin/sh` (`'` vira `'\''`).
pub fn shell_quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

/// Nome do arquivo do pedido: `note-<id>` / `section-<nome>`, só com
/// letras, algarismos e "-".
pub fn build_pin_name(kind: &str, id: &str) -> String {
    format!("{kind}-{}", slug(id))
}

/// O pedido para uma nota: título, ícone, abrir a nota e o trecho no verso.
pub fn build_note_pin(note: &Note, icon: &str) -> Value {
    let snippet = build_note_snippet(note);
    let back: Vec<String> = (!snippet.is_empty()).then_some(snippet).into_iter().collect();
    json!({
        "title": display_title(note),
        "icon": icon,
        "exec": format!("mosaic-notes --note {}", shell_quote(&note.id)),
        "back": back,
    })
}

/// O pedido para um bloco de anotações: o nome e quantas notas tem.
pub fn build_section_pin(name: &str, count: usize, icon: &str) -> Value {
    let notes = match count {
        1 => "1 nota".to_string(),
        n => format!("{n} notas"),
    };
    json!({
        "title": name,
        "icon": icon,
        "exec": format!("mosaic-notes --section {}", shell_quote(name)),
        "back": [notes],
    })
}

/// Grava o pedido em `dir` (atômico: o shell nunca lê meio arquivo).
pub fn write_pin(dir: &Path, name: &str, pin: &Value) -> io::Result<PathBuf> {
    let path = dir.join(format!("{name}.json"));
    write_atomic(&path, &pin.to_string())?;
    Ok(path)
}

/// $XDG_CACHE_HOME/mosaic/pins (ou ~/.cache/mosaic/pins).
pub fn pins_dir() -> PathBuf {
    std::env::var("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".cache"))
        .join("mosaic/pins")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blocks::Block;

    fn note() -> Note {
        Note {
            id: "nota-20261207-133000".into(),
            title: "Feira".into(),
            section: "Casa".into(),
            created: 0,
            updated: 0,
            blocks: vec![Block::bullet("maçã"), Block::bullet("pão")],
        }
    }

    #[test]
    fn shell_quote_survives_spaces_and_quotes() {
        assert_eq!(shell_quote("Casa"), "'Casa'");
        assert_eq!(shell_quote("Viagem a Bonito"), "'Viagem a Bonito'");
        assert_eq!(shell_quote("D'Ávila; rm -rf"), "'D'\\''Ávila; rm -rf'");
    }

    #[test]
    fn build_pin_name_is_a_safe_file_name() {
        assert_eq!(build_pin_name("note", "nota-20261207-133000"), "note-nota-20261207-133000");
        assert_eq!(build_pin_name("section", "Viagem a Bonito"), "section-viagem-a-bonito");
        assert_eq!(build_pin_name("section", "../Ção"), "section-cao");
    }

    #[test]
    fn build_note_pin_opens_the_note() {
        let pin = build_note_pin(&note(), "file:///i/note.svg");
        assert_eq!(pin["title"], "Feira");
        assert_eq!(pin["icon"], "file:///i/note.svg");
        assert_eq!(pin["exec"], "mosaic-notes --note 'nota-20261207-133000'");
        assert_eq!(pin["back"], json!(["maçã pão"]));
        let empty = Note { blocks: vec![], ..note() };
        assert_eq!(build_note_pin(&empty, "")["back"], json!([]));
    }

    #[test]
    fn build_section_pin_opens_the_section() {
        let pin = build_section_pin("Viagem a Bonito", 3, "file:///i/notebook.svg");
        assert_eq!(pin["title"], "Viagem a Bonito");
        assert_eq!(pin["exec"], "mosaic-notes --section 'Viagem a Bonito'");
        assert_eq!(pin["back"], json!(["3 notas"]));
        assert_eq!(build_section_pin("Casa", 1, "")["back"], json!(["1 nota"]));
    }

    #[test]
    fn write_pin_leaves_one_json_file() {
        let dir = std::env::temp_dir().join(format!("mosaic-notes-pins-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = write_pin(&dir, "note-a", &json!({"title": "A"})).unwrap();
        assert_eq!(path, dir.join("note-a.json"));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), r#"{"title":"A"}"#);
        let names: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name()).collect();
        assert_eq!(names, ["note-a.json"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
