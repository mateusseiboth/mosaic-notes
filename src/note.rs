//! Uma nota: front matter (título, bloco, datas) e o corpo em
//! blocos. O arquivo é `<id>.md`.

use crate::blocks::{Block, parse_blocks, plain_text, serialize_blocks};
use crate::date::{format_iso, parse_iso};
use crate::frontmatter::{build_front_matter, quote, split_front_matter};
use crate::text::{build_snippet, collapse_spaces};

/// Onde caem as notas sem bloco ("Notas rápidas" do OneNote).
pub const DEFAULT_SECTION: &str = "Notas rápidas";
/// Título mostrado quando a nota não tem título nem texto.
pub const UNTITLED: &str = "Sem título";
/// Caracteres do trecho mostrado na lista.
pub const SNIPPET_CHARS: usize = 90;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    /// Nome do arquivo sem o `.md`.
    pub id: String,
    pub title: String,
    pub section: String,
    /// Segundos Unix.
    pub created: i64,
    pub updated: i64,
    pub blocks: Vec<Block>,
}

/// Lê o arquivo. Datas que faltam ficam com `fallback` (a data do arquivo);
/// sem bloco, "Notas rápidas".
pub fn parse_note(id: &str, text: &str, fallback: i64) -> Note {
    let (pairs, body) = split_front_matter(text);
    let date = |key| find_value(&pairs, key).and_then(parse_iso).unwrap_or(fallback);
    let section = find_value(&pairs, "section").map(str::trim).filter(|s| !s.is_empty()).unwrap_or(DEFAULT_SECTION);
    Note {
        id: id.to_string(),
        title: find_value(&pairs, "title").unwrap_or_default().trim().to_string(),
        section: section.to_string(),
        created: date("created"),
        updated: date("updated"),
        blocks: parse_blocks(body),
    }
}

/// O arquivo inteiro: front matter e Markdown.
pub fn serialize_note(note: &Note) -> String {
    let pairs = [
        ("title", quote(note.title.trim())),
        ("section", quote(note.section.trim())),
        ("created", format_iso(note.created)),
        ("updated", format_iso(note.updated)),
    ];
    let front = build_front_matter(&pairs);
    let body = serialize_blocks(&note.blocks);
    match body.is_empty() {
        true => front,
        false => format!("{front}\n{body}"),
    }
}

/// O título, ou a primeira linha de texto, ou "Sem título".
pub fn display_title(note: &Note) -> String {
    let title = note.title.trim();
    if !title.is_empty() {
        return title.to_string();
    }
    first_line(&plain_text(&note.blocks)).unwrap_or(UNTITLED).to_string()
}

/// O texto da nota numa linha só, sem o que já virou título.
pub fn build_note_snippet(note: &Note) -> String {
    let text = plain_text(&note.blocks);
    let rest = match note.title.trim().is_empty() {
        true => without_first_line(&text),
        false => &text,
    };
    build_snippet(&collapse_spaces(rest), SNIPPET_CHARS)
}

/// Sem título e sem nada escrito (imagem conta como conteúdo).
pub fn is_blank(title: &str, blocks: &[Block]) -> bool {
    title.trim().is_empty() && blocks.iter().all(|b| !matches!(b, Block::Image { .. }) && b.body().trim().is_empty())
}

/// Valor de uma chave do front matter.
fn find_value<'a>(pairs: &'a [(String, String)], key: &str) -> Option<&'a str> {
    pairs.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
}

/// A primeira linha com texto, aparada.
fn first_line(text: &str) -> Option<&str> {
    text.lines().map(str::trim).find(|l| !l.is_empty())
}

/// O texto sem a primeira linha com texto.
fn without_first_line(text: &str) -> &str {
    let trimmed = text.trim_start();
    trimmed.split_once('\n').map_or("", |(_, rest)| rest)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Note {
        Note {
            id: "nota-20261207-133000".into(),
            title: "Mercado: sábado".into(),
            section: "Casa".into(),
            created: 1_796_650_200,
            updated: 1_796_653_800,
            blocks: vec![Block::text("Levar sacola."), Block::task("leite", false), Block::task("pão", true)],
        }
    }

    #[test]
    fn serialize_note_writes_front_matter_and_markdown() {
        assert_eq!(
            serialize_note(&sample()),
            "---\ntitle: \"Mercado: sábado\"\nsection: \"Casa\"\ncreated: 2026-12-07T13:30:00Z\nupdated: 2026-12-07T14:30:00Z\n---\n\nLevar sacola.\n\n- [ ] leite\n- [x] pão\n"
        );
    }

    #[test]
    fn serialize_note_without_body_ends_at_the_front_matter() {
        let note = Note { blocks: vec![], ..sample() };
        assert!(serialize_note(&note).ends_with("---\n"));
    }

    #[test]
    fn parse_note_reads_what_serialize_note_writes() {
        let note = sample();
        assert_eq!(parse_note(&note.id, &serialize_note(&note), 0), note);
    }

    #[test]
    fn parse_note_fills_what_is_missing() {
        let note = parse_note("solta", "só um texto\n", 42);
        assert_eq!(note.title, "");
        assert_eq!(note.section, DEFAULT_SECTION);
        assert_eq!((note.created, note.updated), (42, 42));
        assert_eq!(note.blocks, vec![Block::text("só um texto")]);
    }

    #[test]
    fn parse_note_tolerates_bad_dates_and_blank_section() {
        let text = "---\ntitle: A\nsection: \"  \"\ncreated: ontem\nupdated: 2026-12-07\npinned: sim\n---\nB";
        let note = parse_note("a", text, 7);
        assert_eq!(note.section, DEFAULT_SECTION);
        assert_eq!(note.created, 7);
        assert_eq!(note.updated, 1_796_601_600);
    }

    #[test]
    fn display_title_falls_back_to_the_first_line() {
        assert_eq!(display_title(&sample()), "Mercado: sábado");
        let untitled = Note { title: "  ".into(), blocks: vec![Block::image("x"), Block::bullet(" comprar pilhas \n")], ..sample() };
        assert_eq!(display_title(&untitled), "comprar pilhas");
        let empty = Note { title: String::new(), blocks: vec![Block::image("x")], ..sample() };
        assert_eq!(display_title(&empty), UNTITLED);
    }

    #[test]
    fn snippet_skips_the_line_used_as_title() {
        assert_eq!(build_note_snippet(&sample()), "Levar sacola. leite pão");
        let untitled = Note { title: String::new(), blocks: vec![Block::text("Primeira\nsegunda")], ..sample() };
        assert_eq!(build_note_snippet(&untitled), "segunda");
    }

    #[test]
    fn is_blank_needs_no_title_and_no_content() {
        assert!(is_blank(" ", &[Block::text(" \n"), Block::bullet("")]));
        assert!(!is_blank("a", &[]));
        assert!(!is_blank("", &[Block::task("x", false)]));
        assert!(!is_blank("", &[Block::image("x.png")]));
    }
}
