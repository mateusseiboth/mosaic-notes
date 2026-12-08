//! Índice de busca: título, bloco e texto de cada nota sem acento e em
//! minúsculas. Toda palavra da busca precisa aparecer na nota.

use crate::blocks::plain_text;
use crate::note::Note;
use crate::text::normalize_text;

/// Uma chave normalizada por nota, na ordem das notas.
#[derive(Debug, Default)]
pub struct SearchIndex {
    keys: Vec<(String, String)>,
}

impl SearchIndex {
    pub fn build(notes: &[Note]) -> Self {
        Self { keys: notes.iter().map(|n| (n.id.clone(), build_search_key(n))).collect() }
    }

    /// As notas que casam, alterada por último primeiro. Busca vazia: nada.
    pub fn find<'a>(&self, notes: &'a [Note], query: &str) -> Vec<&'a Note> {
        let hits: Vec<&str> = self.keys.iter().filter(|(_, key)| matches(key, query)).map(|(id, _)| id.as_str()).collect();
        let mut found: Vec<&Note> = notes.iter().filter(|n| hits.contains(&n.id.as_str())).collect();
        found.sort_by_key(|n| std::cmp::Reverse(n.updated));
        found
    }
}

/// O que a busca enxerga de uma nota.
pub fn build_search_key(note: &Note) -> String {
    normalize_text(&format!("{}\n{}\n{}", note.title, note.section, plain_text(&note.blocks)))
}

/// Toda palavra da busca aparece na chave.
pub fn matches(key: &str, query: &str) -> bool {
    let query = normalize_text(query);
    let mut words = query.split_whitespace().peekable();
    words.peek().is_some() && words.all(|w| key.contains(w))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blocks::Block;

    fn note(id: &str, title: &str, updated: i64, blocks: Vec<Block>) -> Note {
        Note { id: id.into(), title: title.into(), section: "Viagem".into(), created: 0, updated, blocks }
    }

    fn notes() -> Vec<Note> {
        vec![
            note("praia", "Férias na praia", 10, vec![Block::task("protetor solar", false)]),
            note("ata", "Reunião", 30, vec![Block::text("Decisões: orçamento aprovado.")]),
            note("feira", "Feira", 20, vec![Block::bullet("maçã"), Block::bullet("pão")]),
        ]
    }

    #[test]
    fn build_search_key_folds_title_section_and_text() {
        let key = build_search_key(&notes()[0]);
        assert!(key.contains("ferias na praia"));
        assert!(key.contains("viagem"));
        assert!(key.contains("protetor solar"));
    }

    #[test]
    fn matches_needs_every_word() {
        let key = "ferias na praia protetor solar";
        assert!(matches(key, "PRAIA"));
        assert!(matches(key, "  solar   férias "));
        assert!(!matches(key, "praia chuva"));
        assert!(!matches(key, "   "));
    }

    #[test]
    fn find_ignores_accents_and_orders_by_date() {
        let notes = notes();
        let index = SearchIndex::build(&notes);
        let ids = |q: &str| index.find(&notes, q).into_iter().map(|n| n.id.as_str()).collect::<Vec<_>>();
        assert_eq!(ids("orcamento"), ["ata"]);
        assert_eq!(ids("MACA"), ["feira"]);
        assert_eq!(ids("viagem"), ["ata", "feira", "praia"]);
        assert_eq!(ids("a"), ["ata", "feira", "praia"]);
        assert_eq!(ids(""), Vec::<&str>::new());
        assert_eq!(ids("xyz"), Vec::<&str>::new());
    }
}
