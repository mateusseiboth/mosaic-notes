//! Arquivos: uma nota por arquivo Markdown em ~/.local/share/mosaic/notes/
//! (ou $XDG_DATA_HOME/mosaic/notes), as fotos anexadas em `anexos/` ao
//! lado, e o resumo para o bloco dinâmico do shell em
//! ~/.cache/mosaic/notes-tile.json. Gravação atômica: arquivo temporário e
//! rename. No modo demo nada é gravado.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;

use crate::date::format_iso;
use crate::note::{Note, build_note_snippet, display_title, parse_note, serialize_note};
use crate::text::normalize_text;

pub const ATTACHMENTS_DIR: &str = "anexos";
const TILE_FILE: &str = "notes-tile.json";
const IMAGE_EXTENSIONS: &[&str] = &["jpg", "jpeg", "png", "webp", "gif", "bmp"];
/// Quantas fotos o seletor mostra, as mais novas.
const MAX_PICTURES: usize = 300;
/// Até onde o seletor desce nas subpastas de Imagens.
const PICTURE_DEPTH: usize = 3;

/// Resumo da nota mais recente para o bloco dinâmico do shell.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Tile {
    pub title: String,
    pub snippet: String,
    /// Segundos Unix da última alteração.
    pub updated: i64,
}

#[derive(Debug, Default)]
struct Paths {
    dir: PathBuf,
    tile: PathBuf,
}

#[derive(Debug, Default)]
pub struct Store {
    pub notes: Vec<Note>,
    /// `None` no modo demo.
    paths: Option<Paths>,
}

impl Store {
    pub fn open(demo: bool) -> Self {
        if demo {
            return Self::in_memory(crate::demo::demo_notes(now()));
        }
        let paths = Paths { dir: notes_dir(), tile: tile_path() };
        let notes = load_dir(&paths.dir);
        Self { notes, paths: Some(paths) }
    }

    /// Notas já carregadas, sem pasta: o modo demo e os testes.
    pub fn in_memory(notes: Vec<Note>) -> Self {
        Self { notes, paths: None }
    }

    pub fn is_demo(&self) -> bool {
        self.paths.is_none()
    }

    /// A pasta das notas ("" no modo demo).
    pub fn dir(&self) -> Option<&Path> {
        self.paths.as_ref().map(|p| p.dir.as_path())
    }

    /// Relê a pasta (o usuário pode ter mexido nos arquivos).
    pub fn reload(&mut self) {
        let Some(paths) = &self.paths else { return };
        self.notes = load_dir(&paths.dir);
    }

    pub fn save(&self, note: &Note) -> io::Result<()> {
        let Some(paths) = &self.paths else { return Ok(()) };
        write_atomic(&paths.dir.join(format!("{}.md", note.id)), &serialize_note(note))
    }

    pub fn delete(&self, id: &str) -> io::Result<()> {
        let Some(paths) = &self.paths else { return Ok(()) };
        match fs::remove_file(paths.dir.join(format!("{id}.md"))) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            other => other,
        }
    }

    /// Grava (ou apaga, sem notas) o resumo do bloco dinâmico.
    pub fn write_tile(&self) -> io::Result<()> {
        let Some(paths) = &self.paths else { return Ok(()) };
        let Some(tile) = build_tile(&self.notes) else {
            return match fs::remove_file(&paths.tile) {
                Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
                other => other,
            };
        };
        let text = serde_json::to_string(&tile).map_err(io::Error::other)?;
        write_atomic(&paths.tile, &text)
    }

    /// Copia a foto para `anexos/` e devolve o caminho relativo que vai no
    /// Markdown. No modo demo, a própria foto (nada é copiado).
    pub fn attach(&self, source: &Path) -> io::Result<String> {
        let Some(paths) = &self.paths else {
            return Ok(source.to_string_lossy().into_owned());
        };
        if !source.is_file() {
            return Err(io::Error::new(io::ErrorKind::NotFound, "a foto não existe"));
        }
        let dir = paths.dir.join(ATTACHMENTS_DIR);
        fs::create_dir_all(&dir)?;
        let source_name = source.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let name = build_attachment_name(&source_name, |n| dir.join(n).exists());
        fs::copy(source, dir.join(&name))?;
        Ok(format!("{ATTACHMENTS_DIR}/{name}"))
    }

    /// URL `file://` de uma imagem do Markdown (relativa à pasta das notas).
    pub fn image_url(&self, path: &str) -> String {
        match (&self.paths, path.starts_with('/')) {
            (Some(paths), false) => format!("file://{}", paths.dir.join(path).display()),
            _ => format!("file://{path}"),
        }
    }
}

/// Todas as notas `*.md` da pasta (sem subpastas). Pasta que não existe:
/// nenhuma nota.
pub fn load_dir(dir: &Path) -> Vec<Note> {
    let Ok(entries) = fs::read_dir(dir) else { return Vec::new() };
    let mut notes: Vec<Note> = entries.flatten().filter_map(|e| read_note(&e.path())).collect();
    notes.sort_by(|a, b| a.id.cmp(&b.id));
    notes
}

/// "nota-AAAAMMDD-HHMMSS", com "-2", "-3"… se já existir.
pub fn build_note_id(now: i64, exists: impl Fn(&str) -> bool) -> String {
    let stamp: String = format_iso(now).chars().filter(char::is_ascii_digit).collect();
    let base = format!("nota-{}-{}", &stamp[..8], &stamp[8..]);
    first_free(&base, "", exists)
}

/// Nome do anexo a partir do nome da foto: minúsculas, sem acento, só
/// letras, algarismos e "-"; "-2", "-3"… se já existir.
pub fn build_attachment_name(source: &str, exists: impl Fn(&str) -> bool) -> String {
    let path = Path::new(source);
    let ext = path.extension().map(|e| format!(".{}", slug(&e.to_string_lossy()))).unwrap_or_default();
    let stem = slug(&path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default());
    let stem = match stem.is_empty() {
        true => "imagem".to_string(),
        false => stem,
    };
    first_free(&stem, &ext, exists)
}

/// O resumo da nota alterada por último, ou `None` sem notas.
pub fn build_tile(notes: &[Note]) -> Option<Tile> {
    let latest = notes.iter().max_by_key(|n| n.updated)?;
    Some(Tile { title: display_title(latest), snippet: build_note_snippet(latest), updated: latest.updated })
}

/// Fotos da pasta (e subpastas, até 3 níveis), mais novas primeiro.
pub fn list_pictures(dir: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    collect_pictures(dir, PICTURE_DEPTH, &mut found);
    found.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    found.into_iter().take(MAX_PICTURES).map(|(_, p)| p).collect()
}

/// Grava num temporário ao lado e renomeia: quem lê nunca vê meio arquivo.
pub fn write_atomic(path: &Path, text: &str) -> io::Result<()> {
    let dir = path.parent().ok_or_else(|| io::Error::other("caminho sem pasta"))?;
    fs::create_dir_all(dir)?;
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let tmp = dir.join(format!(".{name}.{}.tmp", std::process::id()));
    let written = fs::File::create(&tmp).and_then(|mut file| {
        file.write_all(text.as_bytes())?;
        file.sync_all()
    });
    if let Err(e) = written.and_then(|()| fs::rename(&tmp, path)) {
        let _ = fs::remove_file(&tmp);
        return Err(e);
    }
    Ok(())
}

/// Valor de uma chave de ~/.config/user-dirs.dirs
/// (`XDG_PICTURES_DIR="$HOME/Imagens"`).
pub fn parse_user_dir(text: &str, key: &str, home: &str) -> Option<PathBuf> {
    let value = text
        .lines()
        .map(str::trim)
        .filter(|line| !line.starts_with('#'))
        .find_map(|line| line.strip_prefix(key)?.trim_start().strip_prefix('='))?
        .trim()
        .trim_matches('"');
    let path = value.replacen("$HOME", home, 1);
    (!path.is_empty()).then(|| PathBuf::from(path))
}

pub fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
        .unwrap_or_default()
}

fn home() -> String {
    std::env::var("HOME").unwrap_or_default()
}

fn xdg_dir(var: &str, fallback: &str) -> PathBuf {
    std::env::var(var).map(PathBuf::from).unwrap_or_else(|_| PathBuf::from(home()).join(fallback))
}

/// $XDG_DATA_HOME/mosaic/notes ou ~/.local/share/mosaic/notes.
pub fn notes_dir() -> PathBuf {
    xdg_dir("XDG_DATA_HOME", ".local/share").join("mosaic/notes")
}

/// $XDG_CACHE_HOME/mosaic/notes-tile.json.
pub fn tile_path() -> PathBuf {
    xdg_dir("XDG_CACHE_HOME", ".cache").join("mosaic").join(TILE_FILE)
}

/// A pasta Imagens do usuário (user-dirs.dirs), ou ~/Pictures.
pub fn pictures_dir() -> PathBuf {
    let home = home();
    fs::read_to_string(xdg_dir("XDG_CONFIG_HOME", ".config").join("user-dirs.dirs"))
        .ok()
        .and_then(|text| parse_user_dir(&text, "XDG_PICTURES_DIR", &home))
        .unwrap_or_else(|| PathBuf::from(&home).join("Pictures"))
}

fn modified_secs(meta: &fs::Metadata) -> i64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
        .unwrap_or_default()
}

/// `<id>.md` → o id; temporários (`.x.tmp`) e ocultos ficam de fora.
fn note_id_of(path: &Path) -> Option<String> {
    let is_markdown = path.extension().is_some_and(|e| e == "md");
    let stem = path.file_stem()?.to_string_lossy().into_owned();
    (is_markdown && !stem.starts_with('.')).then_some(stem)
}

fn read_note(path: &Path) -> Option<Note> {
    let id = note_id_of(path)?;
    let meta = fs::metadata(path).ok().filter(fs::Metadata::is_file)?;
    let text = fs::read_to_string(path)
        .inspect_err(|e| eprintln!("mosaic-notes: {}: {e}", path.display()))
        .ok()?;
    Some(parse_note(&id, &text, modified_secs(&meta)))
}

fn is_picture(path: &Path) -> bool {
    path.extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .is_some_and(|e| IMAGE_EXTENSIONS.contains(&e.as_str()))
}

fn is_hidden(path: &Path) -> bool {
    path.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.'))
}

/// Fotos com a data de alteração, descendo até `depth` níveis.
fn collect_pictures(dir: &Path, depth: usize, out: &mut Vec<(i64, PathBuf)>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(meta) = entry.metadata() else { continue };
        if is_hidden(&path) {
            continue;
        }
        if meta.is_dir() && depth > 0 {
            collect_pictures(&path, depth - 1, out);
            continue;
        }
        if meta.is_file() && is_picture(&path) {
            out.push((modified_secs(&meta), path));
        }
    }
}

/// "Foto Praia (1)" → "foto-praia-1".
pub fn slug(text: &str) -> String {
    let folded = normalize_text(text);
    let words: Vec<String> = folded
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_string)
        .collect();
    words.join("-")
}

/// O primeiro nome livre: `base`, `base-2`, `base-3`…
fn first_free(base: &str, ext: &str, exists: impl Fn(&str) -> bool) -> String {
    (1..)
        .map(|n| match n {
            1 => format!("{base}{ext}"),
            n => format!("{base}-{n}{ext}"),
        })
        .find(|name| !exists(name))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blocks::Block;
    use std::sync::atomic::{AtomicU32, Ordering};

    static COUNTER: AtomicU32 = AtomicU32::new(0);

    fn temp_dir() -> PathBuf {
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("mosaic-notes-test-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn store_at(dir: &Path) -> Store {
        Store { notes: Vec::new(), paths: Some(Paths { dir: dir.join("notes"), tile: dir.join("cache/notes-tile.json") }) }
    }

    fn note(id: &str, title: &str, updated: i64) -> Note {
        Note {
            id: id.into(),
            title: title.into(),
            section: "Casa".into(),
            created: updated - 60,
            updated,
           
            blocks: vec![Block::text("corpo da nota")],
        }
    }

    #[test]
    fn save_then_load_dir_gives_the_note_back() {
        let dir = temp_dir();
        let store = store_at(&dir);
        let saved = note("nota-1", "Mercado", 1_796_650_200);
        store.save(&saved).unwrap();
        assert_eq!(load_dir(&dir.join("notes")), vec![saved]);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn load_dir_reads_only_markdown_files() {
        let dir = temp_dir();
        fs::create_dir_all(dir.join("anexos")).unwrap();
        fs::write(dir.join("a.md"), "---\ntitle: A\nupdated: 2026-12-07T13:30:00Z\n---\nx").unwrap();
        fs::write(dir.join("b.txt"), "não é nota").unwrap();
        fs::write(dir.join(".a.md.123.tmp"), "meio arquivo").unwrap();
        fs::write(dir.join("anexos/c.md"), "dentro de anexos").unwrap();
        let notes = load_dir(&dir);
        assert_eq!(notes.len(), 1);
        assert_eq!((notes[0].id.as_str(), notes[0].title.as_str()), ("a", "A"));
        assert_eq!(load_dir(&dir.join("não existe")), vec![]);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn load_dir_uses_the_file_date_when_the_note_has_none() {
        let dir = temp_dir();
        fs::write(dir.join("solta.md"), "texto").unwrap();
        let notes = load_dir(&dir);
        assert!(notes[0].updated > 1_700_000_000);
        assert_eq!(notes[0].created, notes[0].updated);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn delete_removes_the_file() {
        let dir = temp_dir();
        let store = store_at(&dir);
        store.save(&note("nota-1", "A", 1)).unwrap();
        store.delete("nota-1").unwrap();
        assert_eq!(load_dir(&dir.join("notes")), vec![]);
        // Já apagada: não é erro.
        store.delete("nota-1").unwrap();
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn write_tile_writes_the_contract_and_removes_it_without_notes() {
        let dir = temp_dir();
        let mut store = store_at(&dir);
        store.notes = vec![note("a", "Antiga", 100), note("b", "Nova", 200)];
        store.write_tile().unwrap();
        let text = fs::read_to_string(dir.join("cache/notes-tile.json")).unwrap();
        assert_eq!(text, r#"{"title":"Nova","snippet":"corpo da nota","updated":200}"#);
        store.notes.clear();
        store.write_tile().unwrap();
        assert!(!dir.join("cache/notes-tile.json").exists());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn attach_copies_the_picture_into_anexos() {
        let dir = temp_dir();
        let store = store_at(&dir);
        let source = dir.join("Foto da Praia.JPG");
        fs::write(&source, "jpeg").unwrap();
        assert_eq!(store.attach(&source).unwrap(), "anexos/foto-da-praia.jpg");
        assert_eq!(store.attach(&source).unwrap(), "anexos/foto-da-praia-2.jpg");
        assert_eq!(fs::read_to_string(dir.join("notes/anexos/foto-da-praia-2.jpg")).unwrap(), "jpeg");
        assert!(store.attach(&dir.join("sumiu.png")).is_err());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn demo_store_writes_nothing() {
        let store = Store::in_memory(vec![note("a", "A", 1)]);
        assert!(store.is_demo());
        assert!(store.save(&note("b", "B", 2)).is_ok());
        assert!(store.delete("a").is_ok());
        assert!(store.write_tile().is_ok());
        assert_eq!(store.attach(Path::new("/tmp/foto.png")).unwrap(), "/tmp/foto.png");
    }

    #[test]
    fn image_url_resolves_relative_paths() {
        let dir = temp_dir();
        let store = store_at(&dir);
        assert_eq!(store.image_url("anexos/a.png"), format!("file://{}/notes/anexos/a.png", dir.display()));
        assert_eq!(store.image_url("/fotos/b.png"), "file:///fotos/b.png");
        assert_eq!(Store::in_memory(vec![]).image_url("/fotos/b.png"), "file:///fotos/b.png");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn build_note_id_is_unique() {
        assert_eq!(build_note_id(1_796_650_200, |_| false), "nota-20261207-133000");
        let taken = ["nota-20261207-133000", "nota-20261207-133000-2"];
        assert_eq!(build_note_id(1_796_650_200, |id| taken.contains(&id)), "nota-20261207-133000-3");
    }

    #[test]
    fn build_attachment_name_cleans_the_name() {
        assert_eq!(build_attachment_name("Foto Praia (1).JPG", |_| false), "foto-praia-1.jpg");
        assert_eq!(build_attachment_name("ção.png", |_| false), "cao.png");
        assert_eq!(build_attachment_name("😀.webp", |_| false), "imagem.webp");
        assert_eq!(build_attachment_name("semextensao", |_| false), "semextensao");
        assert_eq!(build_attachment_name("a.png", |n| n == "a.png"), "a-2.png");
    }

    #[test]
    fn build_tile_picks_the_last_changed_note() {
        assert_eq!(build_tile(&[]), None);
        let notes = [note("a", "Antiga", 100), note("b", "", 300), note("c", "Meio", 200)];
        assert_eq!(build_tile(&notes), Some(Tile { title: "corpo da nota".into(), snippet: String::new(), updated: 300 }));
    }

    #[test]
    fn list_pictures_finds_images_newest_first() {
        let dir = temp_dir();
        fs::create_dir_all(dir.join("Câmera/2026")).unwrap();
        fs::create_dir_all(dir.join(".thumbnails")).unwrap();
        fs::write(dir.join("velha.jpg"), "x").unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        fs::write(dir.join("Câmera/2026/nova.PNG"), "x").unwrap();
        fs::write(dir.join("texto.txt"), "x").unwrap();
        fs::write(dir.join(".thumbnails/t.png"), "x").unwrap();
        let old = fs::File::options().write(true).open(dir.join("velha.jpg")).unwrap();
        old.set_modified(UNIX_EPOCH + std::time::Duration::from_secs(1_000)).unwrap();
        assert_eq!(list_pictures(&dir), vec![dir.join("Câmera/2026/nova.PNG"), dir.join("velha.jpg")]);
        assert_eq!(list_pictures(&dir.join("não existe")), Vec::<PathBuf>::new());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn write_atomic_replaces_the_file_and_leaves_no_temporary() {
        let dir = temp_dir();
        let path = dir.join("sub").join("n.md");
        write_atomic(&path, "primeiro").unwrap();
        write_atomic(&path, "segundo").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "segundo");
        let names: Vec<_> = fs::read_dir(path.parent().unwrap()).unwrap().map(|e| e.unwrap().file_name()).collect();
        assert_eq!(names, ["n.md"]);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn parse_user_dir_reads_the_xdg_file() {
        let text = "# comentário\nXDG_PICTURES_DIR=\"$HOME/Imagens\"\n";
        assert_eq!(parse_user_dir(text, "XDG_PICTURES_DIR", "/home/u"), Some(PathBuf::from("/home/u/Imagens")));
        assert_eq!(parse_user_dir(text, "XDG_MUSIC_DIR", "/home/u"), None);
        assert_eq!(parse_user_dir("XDG_PICTURES_DIR=\"\"", "XDG_PICTURES_DIR", "/home/u"), None);
    }
}
