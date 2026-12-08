# mosaic-notes

The Notes app of **Mosaic**, a Linux phone shell with the look of Windows Phone 8.1 / 10 Mobile. It is modelled on the note-taking app of Windows Phone 8.1: the "recentes" and "blocos" hub on a band in the accent colour (the phone used purple), notes with a big title, bulleted lists and to-do lists with check boxes, photos, search and pinning to Start.

| Recentes | Blocos | Bloco | Nota |
|---|---|---|---|
| ![Recentes](docs/screenshots/home.png) | ![Blocos](docs/screenshots/sections.png) | ![Bloco](docs/screenshots/section.png) | ![Nota](docs/screenshots/note.png) |

| Lista | Editando | Menu | Localizar | Selecionar |
|---|---|---|---|---|
| ![Lista](docs/screenshots/note-bullets.png) | ![Editando](docs/screenshots/editing.png) | ![Menu](docs/screenshots/note-menu.png) | ![Localizar](docs/screenshots/search.png) | ![Selecionar](docs/screenshots/select.png) |

(Screenshots use demo data: `MOSAIC_NOTES_DEMO=1 cargo run -- --screenshots=docs/screenshots`.)

## What works

- **recentes**: every note, last changed first, with its title, a two-line snippet, the notebook (in the accent colour) and when it changed ("14:30", "ontem", the weekday, or the date).
- **blocos**: the notebooks ("blocos de anotações") with how many notes each has. "Notas rápidas" comes first; tapping one opens its notes. A note without a notebook goes to "Notas rápidas".
- App bar: "nova", "localizar", "fixar" (check the notes to pin to Start, or delete them); menu "novo bloco" (name it, then write its first note: a notebook exists while it has notes).
- **Bloco**: its notes; app bar "nova" (in this notebook), "localizar", "fixar" (pins the notebook to Start).
- **Nota**: the notebook name on the accent band, the title in large light type, the date, then the body:
  - plain text (multi-line);
  - "lista": the line with the cursor becomes a bullet; Enter opens the next bullet, Enter on an empty bullet ends the list, Backspace at the start of an item turns it back into text. Tapping "lista" on a bullet also turns it back into text;
  - "tarefas": the same with to-dos, each with a check box; tapping "tarefas" on a bullet turns it into a to-do;
  - "foto": choose a picture from the Pictures folder (newest first, in a grid); it is copied next to the notes and shown under the line with the cursor. Tap and hold a photo to remove it.
  - Menu: "fixar na tela inicial", "compartilhar" (opens an email with `xdg-email`: the title as subject, the note as text, the photos attached), "excluir".
  - The note saves itself a moment after each change and when you leave it. A new note left empty is not saved; emptying a note deletes it.
- **localizar**: every word typed must appear in the title, notebook or text; accents and case don't matter ("orcamento" finds "orçamento").

The structural edits (Enter in an item, Backspace at the start, the "lista" / "tarefas" / "foto" buttons) are computed in Rust (`src/edit.rs`) and covered by tests, cursor positions included (QML counts in UTF-16).

## Files

One Markdown file per note in `~/.local/share/mosaic/notes/` (or `$XDG_DATA_HOME/mosaic/notes`), named `nota-AAAAMMDD-HHMMSS.md` (UTC; `-2`, `-3`… if taken). The name never changes when the title does. Writes are atomic (temporary file, then rename). Any `*.md` dropped in the folder is read too; its file date is used when the front matter has none.

```markdown
---
title: "Lista de compras"
section: "Notas rápidas"
created: 2026-12-07T13:30:00Z
updated: 2026-12-07T14:10:00Z
---

Passar na feira se der tempo.

- [x] leite
- [ ] pão francês
- maçã

![](anexos/feira.jpg)
```

- Front matter: one `key: value` per line. `title` and `section` are written in double quotes (`\"` and `\\` inside); `created` and `updated` in ISO 8601 UTC. Reading also accepts single quotes, bare values, other time zones (`-04:00`) and dates without time. Unknown keys are ignored.
- Body: paragraphs, `- item` (also `*` and `+`), `- [ ] to-do` / `- [x] done`, and `![](path)` alone on its line for a photo. A text line that would read as one of those is written with a leading `\`.
- Photos are copied to `anexos/` next to the notes (lower case, no accents, `-2` if taken) and referenced by a relative path.

Demo mode (`MOSAIC_NOTES_DEMO=1`) shows made-up notes and writes nothing: no notes, no tile file, no pin requests.

### Start tile contract (`notes-tile.json`)

The last changed note is summed up in `$XDG_CACHE_HOME/mosaic/notes-tile.json` (default `~/.cache/mosaic/notes-tile.json`), for the live tile of the app on Start. It is written when the app starts and after every save or delete (atomically), and removed when there are no notes.

```json
{"title":"Lista de compras","snippet":"leite pão francês café maçã detergente Passar na feira se der tempo.","updated":1796650200}
```

| Key | Type | Meaning |
|---|---|---|
| `title` | string | Title of the last changed note; without one, its first line of text; else "Sem título" |
| `snippet` | string | The note's text on one line (list items included, the line used as title left out), up to 90 characters with "…" |
| `updated` | integer | Unix time (seconds) of that change |

mosaic-shell reads it (`live_tiles.rs`) and shows the title and snippet on the back of the tile.

### Pinning to Start

"fixar" leaves a request for mosaic-shell in `$XDG_CACHE_HOME/mosaic/pins/` (`{"title", "icon", "exec", "back"}`); the shell adds the tile and removes the file.

| Pinned | File | `exec` | Back of the tile |
|---|---|---|---|
| a note | `note-<id>.json` | `mosaic-notes --note '<id>'` | the snippet |
| a notebook | `section-<name>.json` | `mosaic-notes --section '<name>'` | "3 notas" |

Opening a pinned note that no longer exists just shows the list.

Part of Mosaic: see [mosaic-shell](https://github.com/mateusseiboth/mosaic-shell), [mosaic-controls](https://github.com/mateusseiboth/mosaic-controls), [mosaic-people](https://github.com/mateusseiboth/mosaic-people) and [mosaic-settings](https://github.com/mateusseiboth/mosaic-settings).

## Building

Needs Rust, Qt 6 (Base, Declarative) and [mosaic-controls](https://github.com/mateusseiboth/mosaic-controls) next to this repository:

```sh
git clone https://github.com/mateusseiboth/mosaic-controls
git clone https://github.com/mateusseiboth/mosaic-notes
cd mosaic-notes
cargo run                        # your notes
MOSAIC_NOTES_DEMO=1 cargo run    # made-up notes, nothing is saved
cargo test                       # front matter, Markdown, edits, search, files
```

Install `target/release/mosaic-notes` in `PATH` and `dist/org.mosaic.Notes.desktop` in `/usr/share/applications`. The icon is `note.svg` from mosaic-controls.

## Not affiliated with Microsoft

Independent project inspired by the Windows Phone design; not affiliated with or endorsed by Microsoft. Windows Phone is a trademark of Microsoft Corporation.

## License

GPL-3.0-or-later. See [LICENSE](LICENSE).
