//! As listas da tela: "recentes", "blocos" e as notas de um bloco.

use serde::Serialize;

use crate::note::{DEFAULT_SECTION, Note, build_note_snippet, display_title};
use crate::text::normalize_text;

/// Uma nota numa lista.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NoteRow {
    pub id: String,
    pub title: String,
    pub snippet: String,
    pub section: String,
    pub updated: i64,
}

/// Um bloco de anotações em "blocos".
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SectionRow {
    pub name: String,
    pub count: usize,
    pub updated: i64,
}

pub fn build_note_row(note: &Note) -> NoteRow {
    NoteRow {
        id: note.id.clone(),
        title: display_title(note),
        snippet: build_note_snippet(note),
        section: note.section.clone(),
        updated: note.updated,
    }
}

/// A alterada por último primeiro; empate pelo título.
pub fn build_recent_rows<'a>(notes: impl IntoIterator<Item = &'a Note>) -> Vec<NoteRow> {
    let mut rows: Vec<NoteRow> = notes.into_iter().map(build_note_row).collect();
    sort_rows(&mut rows);
    rows
}

/// As notas de um bloco, na mesma ordem de "recentes".
pub fn build_section_notes(notes: &[Note], section: &str) -> Vec<NoteRow> {
    build_recent_rows(notes.iter().filter(|n| n.section == section))
}

/// "Notas rápidas" primeiro, os outros em ordem alfabética sem acento.
pub fn build_section_rows(notes: &[Note]) -> Vec<SectionRow> {
    let mut rows: Vec<SectionRow> = Vec::new();
    for note in notes {
        match rows.iter_mut().find(|r| r.name == note.section) {
            Some(row) => {
                row.count += 1;
                row.updated = row.updated.max(note.updated);
            }
            None => rows.push(SectionRow { name: note.section.clone(), count: 1, updated: note.updated }),
        }
    }
    rows.sort_by_cached_key(|r| (r.name != DEFAULT_SECTION, normalize_text(&r.name)));
    rows
}

/// Alterada por último primeiro, título sem acento.
fn sort_rows(rows: &mut [NoteRow]) {
    rows.sort_by_cached_key(|r| (std::cmp::Reverse(r.updated), normalize_text(&r.title)));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blocks::Block;

    fn note(id: &str, title: &str, section: &str, updated: i64) -> Note {
        Note {
            id: id.into(),
            title: title.into(),
            section: section.into(),
            created: 0,
            updated,
            blocks: vec![Block::text("texto")],
        }
    }

    fn ids(rows: &[NoteRow]) -> Vec<&str> {
        rows.iter().map(|r| r.id.as_str()).collect()
    }

    #[test]
    fn build_note_row_has_title_snippet_and_section() {
        let row = build_note_row(&note("a", "Mercado", "Casa", 10));
        assert_eq!(
            row,
            NoteRow { id: "a".into(), title: "Mercado".into(), snippet: "texto".into(), section: "Casa".into(), updated: 10 }
        );
    }

    #[test]
    fn recent_rows_put_the_newest_first() {
        let notes = [
            note("velha", "B", DEFAULT_SECTION, 10),
            note("nova", "A", DEFAULT_SECTION, 30),
            note("empate-b", "Beta", DEFAULT_SECTION, 20),
            note("empate-a", "Água", DEFAULT_SECTION, 20),
        ];
        assert_eq!(ids(&build_recent_rows(&notes)), ["nova", "empate-a", "empate-b", "velha"]);
    }

    #[test]
    fn section_notes_keep_only_that_section() {
        let notes = [note("a", "A", "Casa", 1), note("b", "B", "Trabalho", 2), note("c", "C", "Casa", 3)];
        assert_eq!(ids(&build_section_notes(&notes, "Casa")), ["c", "a"]);
        assert_eq!(ids(&build_section_notes(&notes, "Viagem")), Vec::<&str>::new());
    }

    #[test]
    fn section_rows_count_notes_with_quick_notes_first() {
        let notes = [
            note("a", "A", "Trabalho", 5),
            note("b", "B", "Ásia", 9),
            note("c", "C", DEFAULT_SECTION, 1),
            note("d", "D", "Trabalho", 7),
            note("e", "E", "casa", 2),
        ];
        assert_eq!(
            build_section_rows(&notes),
            vec![
                SectionRow { name: DEFAULT_SECTION.into(), count: 1, updated: 1 },
                SectionRow { name: "Ásia".into(), count: 1, updated: 9 },
                SectionRow { name: "casa".into(), count: 1, updated: 2 },
                SectionRow { name: "Trabalho".into(), count: 2, updated: 7 },
            ]
        );
        assert_eq!(build_section_rows(&[]), vec![]);
    }
}
