//! O que a tela de edição manda salvar e o que fazer com isso: nada (não
//! mudou ou está vazia), apagar (a nota foi esvaziada) ou gravar.

use serde::Deserialize;

use crate::blocks::{Block, serialize_blocks};
use crate::note::{DEFAULT_SECTION, Note, is_blank};

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Draft {
    /// "" para uma nota nova.
    pub id: String,
    pub section: String,
    pub title: String,
    pub blocks: Vec<Block>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SaveAction {
    Nothing,
    Delete(String),
    Write(Note),
}

pub fn parse_draft(json: &str) -> Option<Draft> {
    serde_json::from_str(json).ok()
}

/// `existing`: a nota salva com o mesmo id, se houver.
pub fn apply_draft(draft: Draft, existing: Option<&Note>, now: i64, new_id: impl FnOnce() -> String) -> SaveAction {
    let Draft { id, section, title, blocks } = draft;
    if is_blank(&title, &blocks) {
        return match id.is_empty() {
            true => SaveAction::Nothing,
            false => SaveAction::Delete(id),
        };
    }
    let title = title.trim().to_string();
    let section = match section.trim() {
        "" => DEFAULT_SECTION.to_string(),
        name => name.to_string(),
    };
    if existing.is_some_and(|n| is_unchanged(n, &title, &section, &blocks)) {
        return SaveAction::Nothing;
    }
    let id = match id.is_empty() {
        true => new_id(),
        false => id,
    };
    SaveAction::Write(Note {
        id,
        title,
        section,
        created: existing.map_or(now, |n| n.created),
        updated: now,
        blocks,
    })
}

/// Título, bloco e Markdown iguais aos da nota salva.
fn is_unchanged(note: &Note, title: &str, section: &str, blocks: &[Block]) -> bool {
    note.title == title && note.section == section && serialize_blocks(&note.blocks) == serialize_blocks(blocks)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn saved() -> Note {
        Note {
            id: "n1".into(),
            title: "Feira".into(),
            section: "Casa".into(),
            created: 100,
            updated: 200,
            blocks: vec![Block::bullet("maçã")],
        }
    }

    fn draft(id: &str, title: &str, blocks: Vec<Block>) -> Draft {
        Draft { id: id.into(), section: "Casa".into(), title: title.into(), blocks }
    }

    #[test]
    fn parse_draft_reads_the_screen_json() {
        let json = r#"{"id":"","section":"Casa","title":"A","blocks":[{"kind":"task","text":"x","checked":true,"url":""}]}"#;
        assert_eq!(parse_draft(json), Some(draft("", "A", vec![Block::task("x", true)])));
        assert_eq!(parse_draft("{}"), Some(Draft::default()));
        assert_eq!(parse_draft("não é json"), None);
    }

    #[test]
    fn a_blank_new_note_is_not_saved() {
        let blank = draft("", " ", vec![Block::text("")]);
        assert_eq!(apply_draft(blank, None, 300, || "novo".into()), SaveAction::Nothing);
    }

    #[test]
    fn emptying_a_saved_note_deletes_it() {
        let blank = draft("n1", "", vec![Block::text(" ")]);
        assert_eq!(apply_draft(blank, Some(&saved()), 300, || "novo".into()), SaveAction::Delete("n1".into()));
    }

    #[test]
    fn a_new_note_gets_an_id_and_dates() {
        let action = apply_draft(draft("", " Mercado ", vec![Block::text("pão")]), None, 300, || "novo".into());
        let SaveAction::Write(note) = action else { panic!("esperava gravar") };
        assert_eq!((note.id.as_str(), note.title.as_str(), note.section.as_str()), ("novo", "Mercado", "Casa"));
        assert_eq!((note.created, note.updated), (300, 300));
    }

    #[test]
    fn a_changed_note_keeps_its_creation_date() {
        let action = apply_draft(draft("n1", "Feira", vec![Block::bullet("maçã"), Block::bullet("uva")]), Some(&saved()), 300, || "x".into());
        let SaveAction::Write(note) = action else { panic!("esperava gravar") };
        assert_eq!((note.id.as_str(), note.created, note.updated), ("n1", 100, 300));
        assert_eq!(note.blocks.len(), 2);
    }

    #[test]
    fn an_unchanged_note_is_not_rewritten() {
        // O texto vazio que a tela mantém no fim não conta como mudança.
        let same = draft("n1", "Feira", vec![Block::bullet("maçã"), Block::text("")]);
        assert_eq!(apply_draft(same, Some(&saved()), 300, || "x".into()), SaveAction::Nothing);
    }

    #[test]
    fn a_blank_section_goes_to_quick_notes() {
        let d = Draft { section: "  ".into(), ..draft("", "A", vec![]) };
        let SaveAction::Write(note) = apply_draft(d, None, 1, || "n".into()) else { panic!("esperava gravar") };
        assert_eq!(note.section, DEFAULT_SECTION);
    }

    #[test]
    fn an_id_that_no_longer_exists_is_saved_as_new() {
        let SaveAction::Write(note) = apply_draft(draft("sumiu", "A", vec![]), None, 5, || "novo".into()) else {
            panic!("esperava gravar")
        };
        assert_eq!((note.id.as_str(), note.created), ("sumiu", 5));
    }
}
