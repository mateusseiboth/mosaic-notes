//! Notas inventadas para o modo demo (`MOSAIC_NOTES_DEMO=1`): nada é lido
//! nem gravado.

use crate::blocks::Block;
use crate::note::{DEFAULT_SECTION, Note};

/// As notas do demo, com datas relativas a `now`.
pub fn demo_notes(now: i64) -> Vec<Note> {
    vec![
        build(
            "demo-compras",
            "Lista de compras",
            DEFAULT_SECTION,
            20 * 60,
            vec![
                Block::task("leite", true),
                Block::task("pão francês", false),
                Block::task("café", false),
                Block::task("maçã", true),
                Block::task("detergente", false),
                Block::text("Passar na feira se der tempo."),
            ],
            now,
        ),
        build(
            "demo-dentista",
            "",
            DEFAULT_SECTION,
            3 * HOUR,
            vec![Block::text("Ligar para o dentista amanhã às 9h\nRemarcar a limpeza para a semana que vem.")],
            now,
        ),
        build(
            "demo-condominio",
            "Reunião de condomínio",
            "Casa",
            DAY + 2 * HOUR,
            vec![
                Block::text("Assembleia na quinta, 19h30, no salão de festas."),
                Block::bullet("troca do portão da garagem"),
                Block::bullet("orçamento da pintura"),
                Block::bullet("horário da piscina no verão"),
                Block::text("Levar a proposta do síndico impressa."),
            ],
            now,
        ),
        build(
            "demo-bonito",
            "Viagem a Bonito",
            "Viagem",
            2 * DAY,
            vec![
                Block::text("Saída dia 20 bem cedo. Reservar os passeios com antecedência."),
                Block::task("flutuação no Rio da Prata", true),
                Block::task("Gruta do Lago Azul", false),
                Block::task("Buraco das Araras", false),
                Block::bullet("protetor solar sem óleo"),
                Block::bullet("sapatilha de neoprene"),
            ],
            now,
        ),
        build(
            "demo-chipa",
            "Receita de chipa",
            "Receitas",
            4 * DAY,
            vec![
                Block::bullet("500 g de polvilho azedo"),
                Block::bullet("200 g de queijo meia cura ralado"),
                Block::bullet("2 ovos"),
                Block::bullet("1/2 xícara de leite"),
                Block::text("Misturar tudo, modelar em ferradura e assar a 200 °C por 25 minutos."),
            ],
            now,
        ),
        build(
            "demo-livros",
            "Livros para ler",
            DEFAULT_SECTION,
            6 * DAY,
            vec![
                Block::task("Grande Sertão: Veredas", false),
                Block::task("Vidas Secas", true),
                Block::task("O Tempo e o Vento", false),
            ],
            now,
        ),
        build(
            "demo-ideias",
            "Ideias para o aniversário",
            "Casa",
            9 * DAY,
            vec![
                Block::text("Festa pequena, só a família."),
                Block::bullet("bolo de prestígio"),
                Block::bullet("playlist dos anos 90"),
            ],
            now,
        ),
    ]
}

const HOUR: i64 = 3600;
const DAY: i64 = 24 * HOUR;

fn build(id: &str, title: &str, section: &str, age: i64, blocks: Vec<Block>, now: i64) -> Note {
    Note {
        id: id.to_string(),
        title: title.to_string(),
        section: section.to_string(),
        created: now - age - 2 * DAY,
        updated: now - age,
        blocks,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::note::{parse_note, serialize_note};

    #[test]
    fn demo_notes_are_valid_and_unique() {
        let notes = demo_notes(1_796_650_200);
        assert!(notes.len() >= 6);
        let mut ids: Vec<&str> = notes.iter().map(|n| n.id.as_str()).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), notes.len());
        assert!(notes.iter().any(|n| n.section == DEFAULT_SECTION));
        assert!(notes.iter().any(|n| n.section != DEFAULT_SECTION));
        assert!(notes.iter().any(|n| n.blocks.iter().any(|b| matches!(b, Block::Task { checked: true, .. }))));
        assert!(notes.iter().any(|n| n.blocks.iter().any(|b| matches!(b, Block::Bullet { .. }))));
        assert!(notes.iter().all(|n| n.updated <= 1_796_650_200 && n.created <= n.updated));
    }

    #[test]
    fn demo_notes_survive_the_file_format() {
        for note in demo_notes(1_796_650_200) {
            assert_eq!(parse_note(&note.id, &serialize_note(&note), 0), note);
        }
    }
}
