//! "compartilhar": abre o email com a nota em texto e as fotos anexadas.
//!
//! `xdg-email --subject <título> --body <texto> [--attach <foto>]…`

use std::path::Path;

use crate::blocks::Block;
use crate::note::{Note, display_title};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Launch {
    pub program: &'static str,
    pub args: Vec<String>,
    /// Texto para o usuário se o programa não abrir.
    pub failure: &'static str,
}

/// A nota em texto simples: "• " nos itens, "[ ]" / "[x]" nas tarefas.
pub fn build_share_text(note: &Note) -> String {
    let mut out = String::new();
    let mut previous_was_list = false;
    for (line, is_list) in note.blocks.iter().filter_map(share_line) {
        let separator = match (out.is_empty(), previous_was_list && is_list) {
            (true, _) => "",
            (false, true) => "\n",
            (false, false) => "\n\n",
        };
        out.push_str(separator);
        out.push_str(&line);
        previous_was_list = is_list;
    }
    out
}

/// `notes_dir`: onde ficam os anexos relativos (`None` no modo demo).
pub fn build_share(note: &Note, notes_dir: Option<&Path>) -> Launch {
    let attachments = note.blocks.iter().filter_map(|b| match b {
        Block::Image { path } => Some(resolve_attachment(path, notes_dir)),
        _ => None,
    });
    let mut args = vec!["--subject".to_string(), display_title(note), "--body".to_string(), build_share_text(note)];
    for path in attachments {
        args.push("--attach".to_string());
        args.push(path);
    }
    Launch { program: "xdg-email", args, failure: "Não foi possível abrir o email." }
}

/// Uma linha de texto da nota e se ela é item de lista.
fn share_line(block: &Block) -> Option<(String, bool)> {
    match block {
        Block::Text { text } => Some((text.trim().to_string(), false)).filter(|(t, _)| !t.is_empty()),
        Block::Bullet { text } => Some((format!("• {text}"), true)),
        Block::Task { text, checked: true } => Some((format!("[x] {text}"), true)),
        Block::Task { text, checked: false } => Some((format!("[ ] {text}"), true)),
        Block::Image { .. } => None,
    }
}

/// O caminho de verdade da foto: relativo à pasta das notas.
fn resolve_attachment(path: &str, notes_dir: Option<&Path>) -> String {
    match notes_dir {
        Some(dir) if !path.starts_with('/') => dir.join(path).to_string_lossy().into_owned(),
        _ => path.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note() -> Note {
        Note {
            id: "n".into(),
            title: "Feira".into(),
            section: "Casa".into(),
            created: 0,
            updated: 0,
           
            blocks: vec![
                Block::text("Sábado cedo."),
                Block::bullet("maçã"),
                Block::task("pão", true),
                Block::task("ovos", false),
                Block::image("anexos/lista.jpg"),
                Block::image("/fotos/banca.png"),
            ],
        }
    }

    #[test]
    fn build_share_text_writes_plain_text() {
        assert_eq!(build_share_text(&note()), "Sábado cedo.\n\n• maçã\n[x] pão\n[ ] ovos");
    }

    #[test]
    fn build_share_runs_xdg_email_with_the_pictures() {
        let launch = build_share(&note(), Some(Path::new("/n")));
        assert_eq!(launch.program, "xdg-email");
        assert_eq!(
            launch.args,
            [
                "--subject",
                "Feira",
                "--body",
                "Sábado cedo.\n\n• maçã\n[x] pão\n[ ] ovos",
                "--attach",
                "/n/anexos/lista.jpg",
                "--attach",
                "/fotos/banca.png"
            ]
        );
        assert!(!launch.failure.contains('—'));
    }

    #[test]
    fn build_share_in_demo_mode_keeps_paths_as_they_are() {
        let launch = build_share(&note(), None);
        assert!(launch.args.contains(&"anexos/lista.jpg".to_string()));
    }
}
