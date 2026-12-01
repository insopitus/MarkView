# MarkView

A fast, local-first Markdown viewer and editor. MarkView is a fork of
[Quiet.md](https://github.com/s1dashu/quiet-md) reduced to a single document
opened where it is: no library, workspace, file-list sidebar, folders, trash or
version history.

## What it does

- Opens `.md`, `.markdown` and `.mdown` files in place, from the command line,
  the system's Open With, or **File › Open Markdown File…**.
- Keeps the original block editor: headings, lists and tasks, quotes, code
  blocks, tables, images and attachments, math, links, callouts and columns.
- Saves automatically after a pause in typing; **⌘S / Ctrl+S** saves at once.
- **⌘⇧S / Ctrl+Shift+S** saves a copy elsewhere.
- A left sidebar with the document outline, styled like Quiet's old library
  sidebar; **⌘] / Ctrl+]** shows and hides it.
- Reading mode (**⌘⌥V / Ctrl+Alt+V**), find and replace, zoom, typewriter mode
  and dark mode.
- Relative links, images and Obsidian-style `[[wiki links]]` resolve from the
  file's own folder.

Deliberately not included: document libraries, top-level workspaces, the file
tree, the trash, import from other note apps, sync, updates and version history.
The left sidebar shows the document's headings, not files.

## Build

```sh
cargo build --release
```

The app is drawn with GPUI. On Windows, build from a Visual Studio developer
shell (or put the Windows SDK's `rc.exe` and the MSVC `link.exe` on `PATH`).

Run the editor with a file:

```sh
cargo run --release -- path/to/note.md
```

## Layout

- `crates/core` (`fdl_core`) is the GPUI-free document engine: the block model,
  the DocxXML format, the editing engine, Markdown import and export, tables and
  whiteboards.
- `src/` is the application: the editor view, rendering, menus and the
  single-document window (`single.rs`).

## Changes in this fork

All changes in this fork were made by an AI/LLM. 本 fork 的所有修改均由
AI/LLM 完成。

## License

MIT. MarkView keeps the upstream Quiet.md copyright and licenses; see
[LICENSE](LICENSE) and [THIRD_PARTY.md](THIRD_PARTY.md).
