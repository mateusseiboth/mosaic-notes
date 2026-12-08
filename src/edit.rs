//! Edições de estrutura que a tela pede ao Rust: Enter num item de lista,
//! Backspace no começo de um bloco, os botões "lista" e "tarefa" da barra
//! e a foto. Cada uma devolve os blocos novos e onde o cursor fica.
//!
//! Posições de cursor são as do QML (unidades UTF-16).

use serde::{Deserialize, Serialize};

use crate::blocks::Block;
use crate::text::{byte_index, utf16_len};

/// Os blocos depois da edição e o bloco/posição que recebe o cursor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Edit {
    pub blocks: Vec<Block>,
    pub focus: usize,
    pub cursor: usize,
}

/// O tipo de lista dos botões da barra.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ListKind {
    Bullet,
    Task,
}

impl ListKind {
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "bullet" => Some(Self::Bullet),
            "task" => Some(Self::Task),
            _ => None,
        }
    }
}

/// Sempre há onde digitar: nota vazia ganha um texto vazio, e uma imagem
/// no fim ganha um texto vazio depois dela.
pub fn ensure_editable(blocks: Vec<Block>) -> Vec<Block> {
    let mut blocks = blocks;
    if matches!(blocks.last(), None | Some(Block::Image { .. })) {
        blocks.push(Block::text(""));
    }
    blocks
}

/// Enter num item: item vazio encerra a lista (vira texto); senão o item
/// se divide no cursor e o novo (tarefa desmarcada) recebe o resto.
pub fn split_item(blocks: &[Block], index: usize, cursor: usize) -> Edit {
    let Some(block) = blocks.get(index).filter(|b| b.is_list()) else {
        return unchanged(blocks, index, cursor);
    };
    let text = block.body();
    if text.trim().is_empty() {
        return item_to_text(blocks, index, "", 0);
    }
    let at = byte_index(text, cursor);
    let mut out = blocks.to_vec();
    out[index] = with_text(block, &text[..at]);
    let next = match block {
        Block::Task { .. } => Block::task(&text[at..], false),
        _ => with_text(block, &text[at..]),
    };
    out.insert(index + 1, next);
    Edit { blocks: out, focus: index + 1, cursor: 0 }
}

/// Backspace no começo do bloco `index`. `None`: nada a fazer.
pub fn join_back(blocks: &[Block], index: usize) -> Option<Edit> {
    let block = blocks.get(index)?;
    if block.is_list() {
        return Some(item_to_text(blocks, index, block.body(), 0));
    }
    let Block::Text { text } = block else { return None };
    let previous = blocks.get(index.checked_sub(1)?)?;
    let mut out = blocks.to_vec();
    match previous {
        Block::Image { .. } => {
            out.remove(index - 1);
            let (merged, focus, shift) = merge_into_text(out, index - 1, text);
            Some(Edit { blocks: ensure_editable(merged), focus, cursor: shift })
        }
        Block::Text { text: before } => {
            out[index - 1] = Block::text(&format!("{before}{text}"));
            out.remove(index);
            Some(Edit { blocks: ensure_editable(out), focus: index - 1, cursor: utf16_len(before) })
        }
        Block::Bullet { text: before } | Block::Task { text: before, .. } => {
            let (first, rest) = text.split_once('\n').unwrap_or((text, ""));
            out[index - 1] = with_text(previous, &format!("{before}{first}"));
            match rest.is_empty() {
                true => drop(out.remove(index)),
                false => out[index] = Block::text(rest),
            }
            Some(Edit { blocks: ensure_editable(out), focus: index - 1, cursor: utf16_len(before) })
        }
    }
}

/// "lista" / "tarefa" na barra, com o cursor no bloco `index`.
pub fn toggle_list(blocks: &[Block], index: Option<usize>, cursor: usize, kind: ListKind) -> Edit {
    let Some((index, block)) = index.and_then(|i| blocks.get(i).map(|b| (i, b))) else {
        return append_item(blocks, kind);
    };
    match block {
        Block::Text { text } => line_to_item(blocks, index, text, cursor, kind),
        Block::Image { .. } => item_after(blocks, index, kind),
        item if kind.is_kind_of(item) => item_to_text(blocks, index, item.body(), cursor),
        item => {
            let mut out = blocks.to_vec();
            out[index] = kind.build(item.body());
            Edit { blocks: out, focus: index, cursor }
        }
    }
}

/// Foto anexada depois da linha do cursor (ou no fim).
pub fn insert_image(blocks: &[Block], index: Option<usize>, cursor: usize, path: &str) -> Edit {
    let Some((index, block)) = index.and_then(|i| blocks.get(i).map(|b| (i, b))) else {
        return image_at_end(blocks, path);
    };
    match block {
        Block::Text { text } => image_in_text(blocks, index, text, cursor, path),
        _ => place_image(blocks.to_vec(), index + 1, path),
    }
}

impl ListKind {
    /// Um item novo deste tipo (tarefa desmarcada).
    fn build(self, text: &str) -> Block {
        match self {
            Self::Bullet => Block::bullet(text),
            Self::Task => Block::task(text, false),
        }
    }

    fn is_kind_of(self, block: &Block) -> bool {
        matches!((self, block), (Self::Bullet, Block::Bullet { .. }) | (Self::Task, Block::Task { .. }))
    }
}

/// O mesmo bloco com outro texto (tarefa mantém a marca).
fn with_text(block: &Block, text: &str) -> Block {
    match block {
        Block::Task { checked, .. } => Block::task(text, *checked),
        Block::Bullet { .. } => Block::bullet(text),
        Block::Text { .. } | Block::Image { .. } => Block::text(text),
    }
}

/// O bloco `index` vira texto e se junta aos textos vizinhos. Devolve o
/// bloco resultante e quanto o começo do texto original andou nele.
fn merge_into_text(mut blocks: Vec<Block>, index: usize, text: &str) -> (Vec<Block>, usize, usize) {
    blocks[index] = Block::text(text);
    let mut focus = index;
    let mut shift = 0;
    if let Some(Block::Text { text: before }) = index.checked_sub(1).and_then(|i| blocks.get(i)) {
        shift = utf16_len(before) + 1;
        let merged = format!("{before}\n{text}");
        blocks[index - 1] = Block::text(&merged);
        blocks.remove(index);
        focus = index - 1;
    }
    if let Some(Block::Text { text: after }) = blocks.get(focus + 1) {
        let merged = format!("{}\n{after}", blocks[focus].body());
        blocks[focus] = Block::text(&merged);
        blocks.remove(focus + 1);
    }
    (blocks, focus, shift)
}

/// Edição que não muda nada além de onde o cursor fica.
fn unchanged(blocks: &[Block], index: usize, cursor: usize) -> Edit {
    match index < blocks.len() {
        true => Edit { blocks: blocks.to_vec(), focus: index, cursor },
        false => Edit { blocks: blocks.to_vec(), focus: blocks.len().saturating_sub(1), cursor: 0 },
    }
}

/// O item vira texto, junto dos vizinhos; o cursor vai para `cursor`
/// dentro do texto do item.
fn item_to_text(blocks: &[Block], index: usize, text: &str, cursor: usize) -> Edit {
    let (blocks, focus, shift) = merge_into_text(blocks.to_vec(), index, text);
    Edit { blocks: ensure_editable(blocks), focus, cursor: shift + cursor }
}

/// Limites (em bytes) da linha do texto que contém o cursor.
fn line_bounds(text: &str, cursor: usize) -> (usize, usize) {
    let at = byte_index(text, cursor);
    let start = text[..at].rfind('\n').map_or(0, |i| i + 1);
    let end = text[at..].find('\n').map_or(text.len(), |i| at + i);
    (start, end)
}

/// A linha do cursor de um texto vira item; o resto continua texto.
fn line_to_item(blocks: &[Block], index: usize, text: &str, cursor: usize, kind: ListKind) -> Edit {
    let (start, end) = line_bounds(text, cursor);
    let before = text[..start].strip_suffix('\n').unwrap_or(&text[..start]);
    let after = text.get(end + 1..).unwrap_or("");
    let line_cursor = cursor.saturating_sub(utf16_len(&text[..start])).min(utf16_len(&text[start..end]));
    let head = (!before.is_empty()).then(|| Block::text(before));
    let focus = index + usize::from(head.is_some());
    let middle = head.into_iter().chain([kind.build(&text[start..end])]).chain((!after.is_empty()).then(|| Block::text(after)));
    let mut out = blocks[..index].to_vec();
    out.extend(middle);
    out.extend_from_slice(&blocks[index + 1..]);
    Edit { blocks: ensure_editable(out), focus, cursor: line_cursor }
}

/// Item novo no fim; um texto vazio no fim dá lugar a ele.
fn append_item(blocks: &[Block], kind: ListKind) -> Edit {
    let mut out = blocks.to_vec();
    if matches!(out.last(), Some(Block::Text { text }) if text.trim().is_empty()) {
        out.pop();
    }
    out.push(kind.build(""));
    let focus = out.len() - 1;
    Edit { blocks: ensure_editable(out), focus, cursor: 0 }
}

/// Item novo logo depois do bloco `index`.
fn item_after(blocks: &[Block], index: usize, kind: ListKind) -> Edit {
    let mut out = blocks.to_vec();
    out.insert(index + 1, kind.build(""));
    Edit { blocks: ensure_editable(out), focus: index + 1, cursor: 0 }
}

/// Coloca a imagem em `at` e o cursor no bloco depois dela.
fn place_image(mut blocks: Vec<Block>, at: usize, path: &str) -> Edit {
    blocks.insert(at, Block::image(path));
    Edit { blocks: ensure_editable(blocks), focus: at + 1, cursor: 0 }
}

/// Imagem depois da linha do cursor, partindo o texto em dois.
fn image_in_text(blocks: &[Block], index: usize, text: &str, cursor: usize, path: &str) -> Edit {
    let (_, end) = line_bounds(text, cursor);
    let before = &text[..end];
    let after = text.get(end + 1..).unwrap_or("");
    let mut out = blocks[..index].to_vec();
    out.extend((!before.trim().is_empty()).then(|| Block::text(before)));
    let at = out.len();
    out.extend((!after.is_empty()).then(|| Block::text(after)));
    out.extend_from_slice(&blocks[index + 1..]);
    place_image(out, at, path)
}

/// Onde vai uma imagem sem cursor: no fim, antes de um texto vazio final.
fn image_at_end(blocks: &[Block], path: &str) -> Edit {
    let trailing_blank = matches!(blocks.last(), Some(Block::Text { text }) if text.trim().is_empty());
    let at = blocks.len() - usize::from(trailing_blank);
    place_image(blocks.to_vec(), at, path)
}

/// Remove o bloco `index` (a foto, ao tocar e segurar); os textos que
/// ficam lado a lado se juntam. O cursor vai para o fim do bloco de cima.
pub fn remove_block(blocks: &[Block], index: usize) -> Option<Edit> {
    if index >= blocks.len() {
        return None;
    }
    let mut out = blocks.to_vec();
    out.remove(index);
    let Some(above) = index.checked_sub(1) else {
        return Some(Edit { blocks: ensure_editable(out), focus: 0, cursor: 0 });
    };
    let cursor = utf16_len(out[above].body());
    let joined = match (&out[above], out.get(index)) {
        (Block::Text { text: a }, Some(Block::Text { text: b })) => Some(format!("{a}\n{b}")),
        _ => None,
    };
    if let Some(text) = joined {
        out[above] = Block::text(&text);
        out.remove(index);
    }
    Some(Edit { blocks: ensure_editable(out), focus: above, cursor })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn edit(blocks: Vec<Block>, focus: usize, cursor: usize) -> Edit {
        Edit { blocks, focus, cursor }
    }

    #[test]
    fn remove_block_joins_the_texts_around_it() {
        let blocks = vec![Block::text("a"), Block::image("x.png"), Block::text("b")];
        assert_eq!(remove_block(&blocks, 1), Some(edit(vec![Block::text("a\nb")], 0, 1)));
        let blocks = vec![Block::bullet("ção"), Block::image("x.png"), Block::text("")];
        assert_eq!(remove_block(&blocks, 1), Some(edit(vec![Block::bullet("ção"), Block::text("")], 0, 3)));
    }

    #[test]
    fn remove_block_keeps_somewhere_to_type() {
        assert_eq!(remove_block(&[Block::image("x.png")], 0), Some(edit(vec![Block::text("")], 0, 0)));
        assert_eq!(remove_block(&[Block::text("a")], 3), None);
    }

    #[test]
    fn list_kind_parse() {
        assert_eq!(ListKind::parse("bullet"), Some(ListKind::Bullet));
        assert_eq!(ListKind::parse("task"), Some(ListKind::Task));
        assert_eq!(ListKind::parse("text"), None);
    }

    #[test]
    fn ensure_editable_adds_a_text_where_needed() {
        assert_eq!(ensure_editable(vec![]), vec![Block::text("")]);
        assert_eq!(ensure_editable(vec![Block::image("a.png")]), vec![Block::image("a.png"), Block::text("")]);
        assert_eq!(ensure_editable(vec![Block::bullet("a")]), vec![Block::bullet("a")]);
    }

    #[test]
    fn split_item_divides_at_the_cursor() {
        let blocks = vec![Block::task("leite e pão", true)];
        assert_eq!(
            split_item(&blocks, 0, 6),
            edit(vec![Block::task("leite ", true), Block::task("e pão", false)], 1, 0)
        );
    }

    #[test]
    fn split_item_counts_the_cursor_in_utf16() {
        let blocks = vec![Block::bullet("ação😀fim")];
        assert_eq!(split_item(&blocks, 0, 6), edit(vec![Block::bullet("ação😀"), Block::bullet("fim")], 1, 0));
    }

    #[test]
    fn split_item_on_an_empty_item_ends_the_list() {
        let blocks = vec![Block::text("antes"), Block::bullet("a"), Block::bullet(""), Block::text("depois")];
        assert_eq!(
            split_item(&blocks, 2, 0),
            edit(vec![Block::text("antes"), Block::bullet("a"), Block::text("\ndepois")], 2, 0)
        );
        let last = vec![Block::bullet("a"), Block::task("  ", false)];
        assert_eq!(split_item(&last, 1, 0), edit(vec![Block::bullet("a"), Block::text("")], 1, 0));
    }

    #[test]
    fn split_item_ignores_text_blocks() {
        let blocks = vec![Block::text("abc")];
        assert_eq!(split_item(&blocks, 0, 1), edit(blocks.clone(), 0, 1));
        assert_eq!(split_item(&blocks, 9, 0), edit(blocks.clone(), 0, 0));
    }

    #[test]
    fn join_back_turns_an_item_into_text_merged_with_its_neighbours() {
        let blocks = vec![Block::text("início"), Block::bullet("meio"), Block::text("fim")];
        assert_eq!(join_back(&blocks, 1), Some(edit(vec![Block::text("início\nmeio\nfim")], 0, 7)));
        let alone = vec![Block::task("só", true)];
        assert_eq!(join_back(&alone, 0), Some(edit(vec![Block::text("só")], 0, 0)));
    }

    #[test]
    fn join_back_moves_the_first_line_of_a_text_into_the_item_above() {
        let blocks = vec![Block::bullet("ovos"), Block::text(" e farinha\nresto")];
        assert_eq!(join_back(&blocks, 1), Some(edit(vec![Block::bullet("ovos e farinha"), Block::text("resto")], 0, 4)));
        let one_line = vec![Block::task("a", false), Block::text("b")];
        assert_eq!(join_back(&one_line, 1), Some(edit(vec![Block::task("ab", false)], 0, 1)));
    }

    #[test]
    fn join_back_after_an_image_removes_the_image() {
        let blocks = vec![Block::text("a"), Block::image("x.png"), Block::text("b")];
        assert_eq!(join_back(&blocks, 2), Some(edit(vec![Block::text("a\nb")], 0, 2)));
    }

    #[test]
    fn join_back_has_nothing_to_do_at_the_top_or_on_an_image() {
        assert_eq!(join_back(&[Block::text("a")], 0), None);
        assert_eq!(join_back(&[Block::text("a"), Block::image("x")], 1), None);
        assert_eq!(join_back(&[Block::text("a")], 5), None);
    }

    #[test]
    fn toggle_list_turns_the_cursor_line_into_an_item() {
        let blocks = vec![Block::text("titulo\nleite\nfim")];
        assert_eq!(
            toggle_list(&blocks, Some(0), 9, ListKind::Bullet),
            edit(vec![Block::text("titulo"), Block::bullet("leite"), Block::text("fim")], 1, 2)
        );
        let single = vec![Block::text("ligar")];
        assert_eq!(toggle_list(&single, Some(0), 5, ListKind::Task), edit(vec![Block::task("ligar", false)], 0, 5));
    }

    #[test]
    fn toggle_list_again_turns_the_item_back_into_text() {
        let blocks = vec![Block::text("titulo"), Block::bullet("leite"), Block::text("fim")];
        assert_eq!(toggle_list(&blocks, Some(1), 2, ListKind::Bullet), edit(vec![Block::text("titulo\nleite\nfim")], 0, 9));
    }

    #[test]
    fn toggle_list_switches_between_bullets_and_tasks() {
        let blocks = vec![Block::task("a", true)];
        assert_eq!(toggle_list(&blocks, Some(0), 1, ListKind::Bullet), edit(vec![Block::bullet("a")], 0, 1));
        let blocks = vec![Block::bullet("a")];
        assert_eq!(toggle_list(&blocks, Some(0), 0, ListKind::Task), edit(vec![Block::task("a", false)], 0, 0));
    }

    #[test]
    fn toggle_list_without_focus_adds_an_item_at_the_end() {
        let blocks = vec![Block::text("nota"), Block::text("")];
        assert_eq!(
            toggle_list(&blocks, None, 0, ListKind::Task),
            edit(vec![Block::text("nota"), Block::task("", false)], 1, 0)
        );
        let blocks = vec![Block::bullet("a")];
        assert_eq!(toggle_list(&blocks, None, 0, ListKind::Bullet), edit(vec![Block::bullet("a"), Block::bullet("")], 1, 0));
    }

    #[test]
    fn toggle_list_on_an_image_adds_an_item_after_it() {
        let blocks = vec![Block::image("x.png"), Block::text("")];
        assert_eq!(
            toggle_list(&blocks, Some(0), 0, ListKind::Bullet),
            edit(vec![Block::image("x.png"), Block::bullet(""), Block::text("")], 1, 0)
        );
    }

    #[test]
    fn insert_image_goes_after_the_cursor_line() {
        let blocks = vec![Block::text("um\ndois\ntrês")];
        assert_eq!(
            insert_image(&blocks, Some(0), 4, "anexos/a.png"),
            edit(vec![Block::text("um\ndois"), Block::image("anexos/a.png"), Block::text("três")], 2, 0)
        );
    }

    #[test]
    fn insert_image_at_the_end_leaves_a_text_to_type_in() {
        let blocks = vec![Block::bullet("a")];
        assert_eq!(
            insert_image(&blocks, Some(0), 1, "x.png"),
            edit(vec![Block::bullet("a"), Block::image("x.png"), Block::text("")], 2, 0)
        );
        let blocks = vec![Block::text("nota"), Block::bullet("a"), Block::text("")];
        assert_eq!(
            insert_image(&blocks, None, 0, "x.png"),
            edit(vec![Block::text("nota"), Block::bullet("a"), Block::image("x.png"), Block::text("")], 3, 0)
        );
    }

    #[test]
    fn insert_image_into_an_empty_text_replaces_it() {
        let blocks = vec![Block::text("")];
        assert_eq!(insert_image(&blocks, Some(0), 0, "x.png"), edit(vec![Block::image("x.png"), Block::text("")], 1, 0));
    }
}
