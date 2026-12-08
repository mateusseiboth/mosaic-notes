//! Front matter no topo do Markdown:
//!
//! ```text
//! ---
//! title: "Lista de compras"
//! section: "Casa"
//! created: 2026-12-07T13:30:00Z
//! updated: 2026-12-07T14:10:00Z
//! ---
//! ```
//!
//! Só pares `chave: valor` numa linha, o subconjunto de YAML que o app
//! grava. Valores entre aspas duplas aceitam `\"` e `\\`; aspas simples
//! também são lidas.

/// Separa o front matter do corpo. Sem front matter (ou sem a linha de
/// fechamento): nenhum par e o texto inteiro como corpo.
pub fn split_front_matter(text: &str) -> (Vec<(String, String)>, &str) {
    let clean = text.strip_prefix('\u{feff}').unwrap_or(text);
    let Some(first_end) = clean.find('\n') else {
        return (Vec::new(), text);
    };
    if clean[..first_end].trim_end() != FENCE {
        return (Vec::new(), text);
    }
    let mut pairs = Vec::new();
    let mut at = first_end + 1;
    while at < clean.len() {
        let end = clean[at..].find('\n').map_or(clean.len(), |i| at + i);
        let line = &clean[at..end];
        let next = (end + 1).min(clean.len());
        if is_fence(line) {
            return (pairs, &clean[next..]);
        }
        pairs.extend(parse_pair(line));
        at = next;
    }
    (Vec::new(), text)
}

/// O bloco `---` … `---` com uma linha por par, terminado em "\n".
pub fn build_front_matter(pairs: &[(&str, String)]) -> String {
    let lines: String = pairs.iter().map(|(key, value)| format!("{key}: {value}\n")).collect();
    format!("{FENCE}\n{lines}{FENCE}\n")
}

/// Valor entre aspas duplas, pronto para o front matter.
pub fn quote(value: &str) -> String {
    let flat = value.split(['\n', '\r']).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" ");
    format!("\"{}\"", flat.replace('\\', "\\\\").replace('"', "\\\""))
}

const FENCE: &str = "---";

fn is_fence(line: &str) -> bool {
    let line = line.trim_end();
    line == FENCE || line == "..."
}

/// `"a \"b\""` → `a "b"`; `'a'` → `a`; o resto fica como está.
fn unquote(value: &str) -> String {
    if let Some(inner) = value.strip_prefix('"').and_then(|v| v.strip_suffix('"')) {
        return unescape(inner);
    }
    value.strip_prefix('\'').and_then(|v| v.strip_suffix('\'')).unwrap_or(value).to_string()
}

fn unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => out.extend(chars.next()),
            _ => out.push(c),
        }
    }
    out
}

/// `chave: valor` → (chave, valor sem aspas).
fn parse_pair(line: &str) -> Option<(String, String)> {
    let (key, value) = line.split_once(':')?;
    let key = key.trim();
    let valid = !key.is_empty() && !key.starts_with('#');
    valid.then(|| (key.to_string(), unquote(value.trim())))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pairs(list: &[(&str, &str)]) -> Vec<(String, String)> {
        list.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
    }

    #[test]
    fn split_front_matter_reads_pairs_and_body() {
        let text = "---\ntitle: Mercado\nupdated: 2026-12-07T14:10:00Z\n---\n- leite\n";
        let (found, body) = split_front_matter(text);
        assert_eq!(found, pairs(&[("title", "Mercado"), ("updated", "2026-12-07T14:10:00Z")]));
        assert_eq!(body, "- leite\n");
    }

    #[test]
    fn split_front_matter_unquotes_values() {
        let text = "---\ntitle: \"Diz \\\"oi\\\": C:\\\\temp\"\nsection: 'Casa'\n---\n";
        let (found, body) = split_front_matter(text);
        assert_eq!(found, pairs(&[("title", "Diz \"oi\": C:\\temp"), ("section", "Casa")]));
        assert_eq!(body, "");
    }

    #[test]
    fn split_front_matter_handles_crlf_and_bom() {
        let text = "\u{feff}---\r\ntitle: Ata\r\n---\r\ncorpo\r\n";
        let (found, body) = split_front_matter(text);
        assert_eq!(found, pairs(&[("title", "Ata")]));
        assert_eq!(body, "corpo\r\n");
    }

    #[test]
    fn split_front_matter_ignores_lines_without_a_key() {
        let text = "---\n# comentário\ntitle: A\nsolto\n: sem chave\n---\nB";
        let (found, body) = split_front_matter(text);
        assert_eq!(found, pairs(&[("title", "A")]));
        assert_eq!(body, "B");
    }

    #[test]
    fn text_without_front_matter_is_all_body() {
        assert_eq!(split_front_matter("só texto\n"), (vec![], "só texto\n"));
        assert_eq!(split_front_matter("---\ntitle: sem fim\n"), (vec![], "---\ntitle: sem fim\n"));
        assert_eq!(split_front_matter(""), (vec![], ""));
    }

    #[test]
    fn closing_fence_at_end_of_file_is_accepted() {
        let (found, body) = split_front_matter("---\ntitle: A\n---");
        assert_eq!(found, pairs(&[("title", "A")]));
        assert_eq!(body, "");
    }

    #[test]
    fn build_front_matter_round_trips() {
        let built = build_front_matter(&[("title", quote("Diz \"oi\": C:\\temp")), ("pinned", "true".to_string())]);
        assert_eq!(built, "---\ntitle: \"Diz \\\"oi\\\": C:\\\\temp\"\npinned: true\n---\n");
        let (found, body) = split_front_matter(&built);
        assert_eq!(found, pairs(&[("title", "Diz \"oi\": C:\\temp"), ("pinned", "true")]));
        assert_eq!(body, "");
    }

    #[test]
    fn quote_flattens_line_breaks() {
        assert_eq!(quote("linha 1\nlinha 2"), "\"linha 1 linha 2\"");
    }
}
