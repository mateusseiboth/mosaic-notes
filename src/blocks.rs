//! Corpo da nota: Markdown ↔ blocos que a tela edita.
//!
//! - texto: parágrafos (linhas em branco dentro dele ficam);
//! - `- item` (ou `*`, `+`): lista com marcadores;
//! - `- [ ] tarefa` / `- [x] tarefa`: lista de tarefas;
//! - `![](anexos/foto.jpg)` sozinho na linha: imagem.
//!
//! Linha de texto que pareceria lista ou imagem é gravada com `\` na frente
//! (escape do Markdown) e lida de volta sem ele.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Block {
    Text {
        text: String,
    },
    Bullet {
        text: String,
    },
    Task {
        text: String,
        #[serde(default)]
        checked: bool,
    },
    Image {
        path: String,
    },
}

impl Block {
    pub fn text(text: &str) -> Self {
        Self::Text { text: text.to_string() }
    }
    pub fn bullet(text: &str) -> Self {
        Self::Bullet { text: text.to_string() }
    }
    pub fn task(text: &str, checked: bool) -> Self {
        Self::Task { text: text.to_string(), checked }
    }
    pub fn image(path: &str) -> Self {
        Self::Image { path: path.to_string() }
    }

    /// O texto editável do bloco ("" para imagem).
    pub fn body(&self) -> &str {
        match self {
            Self::Text { text } | Self::Bullet { text } | Self::Task { text, .. } => text,
            Self::Image { .. } => "",
        }
    }

    pub fn is_list(&self) -> bool {
        matches!(self, Self::Bullet { .. } | Self::Task { .. })
    }
}

/// Markdown → blocos.
pub fn parse_blocks(body: &str) -> Vec<Block> {
    let mut out = Vec::new();
    let mut run = TextRun::default();
    for raw in body.lines() {
        match classify(raw) {
            Line::Blank => run.push(""),
            Line::Text(line) => run.push(unescape_line(line)),
            Line::Item(item) => {
                run.flush(&mut out);
                out.push(item);
            }
            Line::Image(path) => {
                run.flush(&mut out);
                out.push(Block::image(path));
            }
        }
    }
    run.flush(&mut out);
    out
}

/// Blocos → Markdown, terminado em "\n" ("" sem conteúdo). Texto vazio
/// some; item de lista vazio fica.
pub fn serialize_blocks(blocks: &[Block]) -> String {
    let mut out = String::new();
    let mut previous_was_list = false;
    for block in blocks.iter().filter(|b| is_written(b)) {
        let separator = match (out.is_empty(), previous_was_list && block.is_list()) {
            (true, _) => "",
            (false, true) => "\n",
            (false, false) => "\n\n",
        };
        out.push_str(separator);
        out.push_str(&serialize_item(block));
        previous_was_list = block.is_list();
    }
    if !out.is_empty() {
        out.push('\n');
    }
    out
}

/// O texto de todos os blocos, um por linha (busca e trecho).
pub fn plain_text(blocks: &[Block]) -> String {
    blocks.iter().map(Block::body).filter(|t| !t.is_empty()).collect::<Vec<_>>().join("\n")
}

/// Uma linha do Markdown, já classificada.
#[derive(Debug, PartialEq, Eq)]
enum Line<'a> {
    Blank,
    Item(Block),
    Image(&'a str),
    Text(&'a str),
}

/// "- x", "* x", "+ x" (ou só o marcador) → o texto depois dele.
fn strip_marker(line: &str) -> Option<&str> {
    let rest = line.strip_prefix(['-', '*', '+'])?;
    match rest.chars().next() {
        None => Some(""),
        Some(' ') => Some(&rest[1..]),
        Some(_) => None,
    }
}

/// "[ ] x" / "[x] x" → (marcada, texto).
fn strip_checkbox(text: &str) -> Option<(bool, &str)> {
    let checked = match text.get(..3)? {
        "[ ]" => false,
        "[x]" | "[X]" => true,
        _ => return None,
    };
    let rest = &text[3..];
    match rest.chars().next() {
        None => Some((checked, "")),
        Some(' ') => Some((checked, &rest[1..])),
        Some(_) => None,
    }
}

/// "![alt](caminho)" ou "![alt](<caminho>)" ocupando a linha toda.
fn parse_image(line: &str) -> Option<&str> {
    let rest = line.strip_prefix("![")?.strip_suffix(')')?;
    let (_, path) = rest.split_once("](")?;
    let path = path.strip_prefix('<').and_then(|p| p.strip_suffix('>')).unwrap_or(path);
    (!path.is_empty() && !path.contains("](")).then_some(path)
}

fn parse_item(line: &str) -> Option<Block> {
    let text = strip_marker(line)?;
    let block = strip_checkbox(text).map_or_else(|| Block::bullet(text), |(checked, task)| Block::task(task, checked));
    Some(block)
}

fn classify(raw: &str) -> Line<'_> {
    let line = raw.trim_end();
    let content = line.trim_start();
    if content.is_empty() {
        return Line::Blank;
    }
    if let Some(item) = parse_item(content) {
        return Line::Item(item);
    }
    if let Some(path) = parse_image(content) {
        return Line::Image(path);
    }
    Line::Text(line)
}

/// Linha de texto lida de volta: tira o `\` do escape.
fn unescape_line(line: &str) -> &str {
    line.strip_prefix('\\').unwrap_or(line)
}

/// Linha de texto que o Markdown leria como outra coisa ganha um `\`.
fn escape_line(line: &str) -> String {
    let literal = matches!(classify(line), Line::Text(_) | Line::Blank) && !line.trim_start().starts_with('\\');
    match literal {
        true => line.to_string(),
        false => format!("\\{}", line.trim_start()),
    }
}

/// Acumula as linhas de um parágrafo até a próxima lista ou imagem.
#[derive(Default)]
struct TextRun {
    lines: Vec<String>,
}

impl TextRun {
    fn push(&mut self, line: &str) {
        self.lines.push(line.to_string());
    }

    /// O bloco de texto (sem linhas em branco nas pontas), se houver texto.
    fn flush(&mut self, out: &mut Vec<Block>) {
        let lines = std::mem::take(&mut self.lines);
        let text = lines.join("\n");
        let text = text.trim_matches('\n');
        if !text.trim().is_empty() {
            out.push(Block::text(text));
        }
    }
}

fn serialize_item(block: &Block) -> String {
    match block {
        Block::Bullet { text } => format!("- {text}"),
        Block::Task { text, checked: true } => format!("- [x] {text}"),
        Block::Task { text, checked: false } => format!("- [ ] {text}"),
        Block::Text { text } => text.lines().map(escape_line).collect::<Vec<_>>().join("\n"),
        Block::Image { path } => serialize_image(path),
    }
}

fn serialize_image(path: &str) -> String {
    match path.contains([' ', '(', ')']) {
        true => format!("![](<{path}>)"),
        false => format!("![]({path})"),
    }
}

/// Texto só com espaços não é gravado.
fn is_written(block: &Block) -> bool {
    !matches!(block, Block::Text { text } if text.trim().is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_blocks_reads_paragraphs_lists_tasks_and_images() {
        let body = "Para o fim de semana.\nSem pressa.\n\n- pão\n* leite\n+ café\n\n- [ ] ligar para a Ana\n- [x] pagar a luz\n\n![foto](anexos/feira.jpg)\n\nFim.\n";
        assert_eq!(
            parse_blocks(body),
            vec![
                Block::text("Para o fim de semana.\nSem pressa."),
                Block::bullet("pão"),
                Block::bullet("leite"),
                Block::bullet("café"),
                Block::task("ligar para a Ana", false),
                Block::task("pagar a luz", true),
                Block::image("anexos/feira.jpg"),
                Block::text("Fim."),
            ]
        );
    }

    #[test]
    fn parse_blocks_accepts_task_variants() {
        assert_eq!(
            parse_blocks("- [X] a\n* [ ] b\n- [x]\n- [ ]"),
            vec![Block::task("a", true), Block::task("b", false), Block::task("", true), Block::task("", false)]
        );
    }

    #[test]
    fn parse_blocks_keeps_blank_lines_inside_text() {
        assert_eq!(parse_blocks("\n\na\n\n\nb\n\n"), vec![Block::text("a\n\n\nb")]);
    }

    #[test]
    fn parse_blocks_reads_empty_items_and_indented_lists() {
        assert_eq!(parse_blocks("-\n- \n  - dentro"), vec![Block::bullet(""), Block::bullet(""), Block::bullet("dentro")]);
    }

    #[test]
    fn dashes_that_are_not_lists_stay_text() {
        assert_eq!(parse_blocks("---\n-5 graus\n1. um"), vec![Block::text("---\n-5 graus\n1. um")]);
    }

    #[test]
    fn parse_blocks_reads_images_in_angle_brackets() {
        assert_eq!(parse_blocks("![](<anexos/minha foto (1).png>)"), vec![Block::image("anexos/minha foto (1).png")]);
        // Imagem no meio de uma frase é texto.
        assert_eq!(parse_blocks("veja ![](a.png) aqui"), vec![Block::text("veja ![](a.png) aqui")]);
    }

    #[test]
    fn parse_blocks_of_nothing_is_empty() {
        assert_eq!(parse_blocks(""), vec![]);
        assert_eq!(parse_blocks("\n \n"), vec![]);
    }

    #[test]
    fn serialize_blocks_writes_markdown() {
        let blocks = vec![
            Block::text("Para o fim de semana.\nSem pressa."),
            Block::bullet("pão"),
            Block::bullet("leite"),
            Block::task("ligar", false),
            Block::task("pagar", true),
            Block::image("anexos/feira.jpg"),
            Block::text("Fim."),
        ];
        assert_eq!(
            serialize_blocks(&blocks),
            "Para o fim de semana.\nSem pressa.\n\n- pão\n- leite\n- [ ] ligar\n- [x] pagar\n\n![](anexos/feira.jpg)\n\nFim.\n"
        );
    }

    #[test]
    fn serialize_blocks_drops_empty_text_and_keeps_empty_items() {
        let blocks = vec![Block::text(""), Block::bullet(""), Block::task("", false), Block::text("  \n ")];
        assert_eq!(serialize_blocks(&blocks), "- \n- [ ] \n");
        assert_eq!(serialize_blocks(&[]), "");
    }

    #[test]
    fn serialize_blocks_escapes_text_that_looks_like_markdown() {
        let blocks = vec![Block::text("- não é lista\n* nem isto\n![nem](imagem.png)\n\\barra")];
        let markdown = serialize_blocks(&blocks);
        assert_eq!(markdown, "\\- não é lista\n\\* nem isto\n\\![nem](imagem.png)\n\\\\barra\n");
        assert_eq!(parse_blocks(&markdown), blocks);
    }

    #[test]
    fn serialize_blocks_puts_paths_with_spaces_in_angle_brackets() {
        assert_eq!(serialize_blocks(&[Block::image("anexos/a b.png")]), "![](<anexos/a b.png>)\n");
    }

    #[test]
    fn round_trip_keeps_the_blocks() {
        let blocks = vec![
            Block::bullet("um"),
            Block::text("meio\n\ncom vão"),
            Block::task("tarefa", true),
            Block::bullet("de novo"),
            Block::image("anexos/x.png"),
            Block::image("anexos/y.png"),
            Block::text("- fim"),
        ];
        assert_eq!(parse_blocks(&serialize_blocks(&blocks)), blocks);
    }

    #[test]
    fn task_json_is_what_the_screen_sends() {
        let block: Block = serde_json::from_str(r#"{"kind":"task","text":"a","url":"ignorado"}"#).unwrap();
        assert_eq!(block, Block::task("a", false));
        assert_eq!(serde_json::to_string(&Block::bullet("b")).unwrap(), r#"{"kind":"bullet","text":"b"}"#);
    }

    #[test]
    fn plain_text_lists_the_text_of_every_block() {
        let blocks = vec![Block::text("a\nb"), Block::image("x.png"), Block::task("c", true), Block::bullet("d")];
        assert_eq!(plain_text(&blocks), "a\nb\nc\nd");
    }

    #[test]
    fn body_and_is_list() {
        assert_eq!(Block::task("t", false).body(), "t");
        assert_eq!(Block::image("x").body(), "");
        assert!(Block::bullet("").is_list());
        assert!(Block::task("", true).is_list());
        assert!(!Block::text("").is_list());
        assert!(!Block::image("x").is_list());
    }
}
