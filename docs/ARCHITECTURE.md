# Architecture

MarkView is a single-document Markdown editor. A window holds one file, opened
where it is: no library, file-list sidebar, workspace, trash or version
history. The editing engine is shared with Quiet.md and still supports every
block the editor can draw, including tables and whiteboards; the Markdown file
is the only saved form. A left sidebar shows the document outline, replacing
the old library's file tree.

The Cargo workspace has two crates:

- **`crates/core` (`fdl_core`)** is the GPUI-free document engine: the block
  model, DocxXML, the editing engine and undo, Markdown import and export, the
  table model and whiteboard model and algorithms. `cargo test -p fdl_core`
  covers it independently of GPUI.
- **The root crate (`mark-view`)** owns the window, the editor view, rendering,
  menus and the single-file host. `main.rs` re-exports the core modules at the
  crate root (`crate::model`, `crate::markdown`, …); `editor/mod.rs`
  re-exports `editor::core` and `editor::table_ops`.

```text
main.rs — window, menu bar, startup
  └─ single.rs — Single: one Markdown file, the outline sidebar, open/save/read mode
       └─ editor::Editor (view.rs) — open document
            └─ editor::Core (core.rs) — document, selection and undo stack [core]
```

## Layers

| Layer | Files | Responsibility |
|---|---|---|
| Model | `crates/core/src/model.rs` | Plain data: `Document`, `Block`, `BlockKind`, `RichText` (text and style runs), and `Inline { kind, xml }`. `BlockKind::nests()` controls nesting. |
| Format | `crates/core/src/docxml.rs` | Converts between DocxXML and `Document`, keeping unknown elements and producing stable output. |
| Markdown | `crates/core/src/markdown.rs` | `parse_file` reads a Markdown file as a page; `write_file_with` writes it back, preserving the front matter and unchanged blocks' formatting. |
| Editing engine | `crates/core/src/editor/core.rs`, `table_ops.rs` | Typing, deletion, merging, indentation, conversion, dragging, tables, folding, inline objects and undo. |
| Editor view | `src/editor/*` | Translates keyboard and pointer events into Core calls and handles overlays, menus and block interactions. |
| Rendering | `src/editor/render.rs`, `text.rs` | Reads blocks and creates GPUI elements; `text.rs` draws rich text. |
| Host | `src/single.rs` | Opens a file from the command line or the system, creates the editor, draws the outline sidebar (the old library sidebar's surface and rows), saves after a pause in typing, and saves as / reads / writes the file in place. |
| Shared UI | `src/design/`, `src/theme.rs`, `src/ui.rs`, `src/input.rs` | The design system, document theme, shared controls and text fields. |

## Editing flow

1. On an edit event the view calls `core.checkpoint(kind)`. This takes an undo
   snapshot, increments `generation` and sets `dirty`. Consecutive typing in
   the same block coalesces when keystrokes are less than 700 ms apart.
2. A Core method updates `core.doc` and/or `core.sel`.
3. Typing and navigation call `Editor::changed()`; independent targets use
   `changed_preserving_viewport()`. Both emit `EditorEvent::Changed`.
4. `Single` receives `Changed`, marks the file unsaved and schedules a write
   after a 500 ms pause (never more than 2 s after the oldest unsaved edit).
   `EditorEvent::Save` (⌘S) and leaving the window write at once.
5. The write uses `markdown::write_file_with` with the file's folder as the
   base and the file's current text as `original`, so untouched blocks keep
   their formatting. Pictures the file references elsewhere are copied beside
   it.

## Undo

Each `Snapshot` holds a complete `Document`. A `VecDeque` retains up to 500
steps with an approximate 256 MB budget. Every change, including folding,
increments `generation` so rendering caches and the table of contents can
detect stale results.

## Rendering and virtualization

- A GPUI `List` contains the title area, visible top-level blocks and the
  references section.
- Children of text, heading and list blocks get separate rows.
- `sync_items` uses `hash_block` as the row key and splices only the interval
  between the unchanged prefix and suffix.
- The scrollbar estimates unmeasured rows from the average row height.

## Core module map

| Module | Contents |
|---|---|
| `model.rs` | Document model, inline object types and `display_title` |
| `docxml.rs` | DocxXML parsing and serialization |
| `markdown.rs` | Markdown import (`parse_file`) and export (`write_file_with`) |
| `paste.rs` | HTML and Markdown to blocks, shared by paste and import |
| `editor/core.rs` | Editing engine |
| `editor/table_ops.rs` | Table operations and cell selection |
| `whiteboard.rs`, `board/` | Board blocks and the Excalidraw-compatible model |
| `table/` | Database blocks and their files |
| `lang.rs`, `spacing.rs`, `palette.rs`, `time.rs` | Syntax names, CJK spacing, colours, dates |

## Interface languages

`settings::Lang` supports Simplified Chinese, Traditional Chinese, English,
Japanese, Korean, Spanish, French, Arabic and Turkish. Use
`settings::text` / `label` for mapped static strings, `settings::tr` for
paired strings and `localized_format!` for parameterized strings. The lookup
tables live in `src/l10n/`. `cargo test -p mark-view l10n` verifies that every
key still exists in the source and that placeholders match.
