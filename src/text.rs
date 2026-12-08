//! Texto: comparação sem acento (busca), trecho de uma nota e posições de
//! cursor do QML (UTF-16) convertidas para índices de `String` (UTF-8).

/// A letra base das latinas acentuadas mais comuns. `None`: fica como está.
fn fold_char(c: char) -> Option<&'static str> {
    let folded = match c {
        // Acentos combinantes (texto decomposto): somem.
        '\u{0300}'..='\u{036f}' => "",
        'á' | 'à' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ă' | 'ą' => "a",
        'ç' | 'ć' | 'ĉ' | 'ċ' | 'č' => "c",
        'ď' | 'đ' => "d",
        'é' | 'è' | 'ê' | 'ë' | 'ē' | 'ĕ' | 'ė' | 'ę' | 'ě' => "e",
        'ĝ' | 'ğ' | 'ġ' | 'ģ' => "g",
        'ĥ' | 'ħ' => "h",
        'í' | 'ì' | 'î' | 'ï' | 'ĩ' | 'ī' | 'ĭ' | 'į' | 'ı' => "i",
        'ĵ' => "j",
        'ķ' => "k",
        'ĺ' | 'ļ' | 'ľ' | 'ŀ' | 'ł' => "l",
        'ñ' | 'ń' | 'ņ' | 'ň' => "n",
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' | 'ø' | 'ō' | 'ŏ' | 'ő' => "o",
        'ŕ' | 'ŗ' | 'ř' => "r",
        'ś' | 'ŝ' | 'ş' | 'š' => "s",
        'ţ' | 'ť' | 'ŧ' => "t",
        'ú' | 'ù' | 'û' | 'ü' | 'ũ' | 'ū' | 'ŭ' | 'ů' | 'ű' | 'ų' => "u",
        'ŵ' => "w",
        'ý' | 'ÿ' | 'ŷ' => "y",
        'ź' | 'ż' | 'ž' => "z",
        'ß' => "ss",
        'æ' => "ae",
        'œ' => "oe",
        _ => return None,
    };
    Some(folded)
}

/// Minúsculas e sem acento ("Água" → "agua"), para buscar.
pub fn normalize_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars().flat_map(char::to_lowercase) {
        match fold_char(c) {
            Some(folded) => out.push_str(folded),
            None => out.push(c),
        }
    }
    out
}

/// Espaços, quebras e tabulações viram um espaço só; pontas aparadas.
pub fn collapse_spaces(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Até `max` caracteres do texto numa linha só, com "…" se cortou.
pub fn build_snippet(text: &str, max: usize) -> String {
    let flat = collapse_spaces(text);
    if flat.chars().count() <= max {
        return flat;
    }
    let cut: String = flat.chars().take(max.saturating_sub(1)).collect();
    format!("{}…", cut.trim_end())
}

/// Tamanho do texto em unidades UTF-16 (o que o QML chama de posição).
pub fn utf16_len(text: &str) -> usize {
    text.chars().map(char::len_utf16).sum()
}

/// Índice de byte para a posição UTF-16 `pos` (cortado no fim do texto e
/// nunca no meio de um caractere).
pub fn byte_index(text: &str, pos: usize) -> usize {
    let mut units = 0;
    for (byte, c) in text.char_indices() {
        units += c.len_utf16();
        if units > pos {
            return byte;
        }
    }
    text.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_text_removes_accents_and_case() {
        assert_eq!(normalize_text("Água"), "agua");
        assert_eq!(normalize_text("ÉRICA São João"), "erica sao joao");
        assert_eq!(normalize_text("Conceição Müller"), "conceicao muller");
        assert_eq!(normalize_text("Ñandú"), "nandu");
    }

    #[test]
    fn normalize_text_drops_combining_marks() {
        assert_eq!(normalize_text("Pa\u{303}o"), "pao");
    }

    #[test]
    fn normalize_text_keeps_other_characters() {
        assert_eq!(normalize_text("Loja 24h!"), "loja 24h!");
        assert_eq!(normalize_text(""), "");
    }

    #[test]
    fn collapse_spaces_joins_lines() {
        assert_eq!(collapse_spaces("  leite\n\n pão\t ovos "), "leite pão ovos");
        assert_eq!(collapse_spaces("\n \n"), "");
    }

    #[test]
    fn build_snippet_cuts_long_text_with_ellipsis() {
        assert_eq!(build_snippet("comprar leite\ne pão", 40), "comprar leite e pão");
        assert_eq!(build_snippet("abcdefghij", 5), "abcd…");
        assert_eq!(build_snippet("ação ação", 6), "ação…");
        assert_eq!(build_snippet("", 10), "");
    }

    #[test]
    fn build_snippet_counts_characters_not_bytes() {
        assert_eq!(build_snippet("ééééé", 5), "ééééé");
        assert_eq!(build_snippet("éééééé", 5), "éééé…");
    }

    #[test]
    fn utf16_len_counts_surrogate_pairs_twice() {
        assert_eq!(utf16_len("abc"), 3);
        assert_eq!(utf16_len("ção"), 3);
        assert_eq!(utf16_len("a😀b"), 4);
    }

    #[test]
    fn byte_index_maps_qml_positions() {
        assert_eq!(byte_index("ção x", 0), 0);
        assert_eq!(byte_index("ção x", 1), 2);
        assert_eq!(byte_index("ção x", 3), 5);
        assert_eq!(byte_index("a😀b", 3), 5);
        // Além do fim: o fim.
        assert_eq!(byte_index("abc", 10), 3);
        // No meio de um par substituto: o começo do caractere.
        assert_eq!(byte_index("a😀b", 2), 1);
    }
}
