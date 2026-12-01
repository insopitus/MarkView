# Development guidelines for contributors and agents

Read README.md and docs/ARCHITECTURE.md first. Keep AGENTS.md and CLAUDE.md
identical whenever you edit either file.

## Scope: a single-file Markdown editor

MarkView is a fork of Quiet.md reduced to one Markdown document opened where it
is. The editor engine and its block types are kept. The left sidebar holds the
document outline (`src/single.rs`), not files. Do not reintroduce the library,
top-level workspaces, the file-list sidebar or folder tree, the trash, search
across a library, sync, updates, quick notes or version history. Adding a
library-backed feature is a change of scope, not a feature request.

## Code

- **Do not run rustfmt.** Match the deliberately compact style and comment
  density of the surrounding code.
- **The document engine lives in `crates/core` (`fdl_core`) and is independent
  of GPUI.** Keep the model, format, editing engine, Markdown import/export,
  tables and whiteboards there. Core modules may reference only other core
  modules within the workspace. UI code belongs in the root crate.
- **Change document structure through `editor::Core`.** Call `checkpoint`,
  invoke the Core method, then call `Editor::changed()`. Add each new
  structural operation to the random choices in `step` in `fuzz_tests.rs`.
- Only blocks for which `BlockKind::nests()` is true and containers (quotes,
  callouts, column groups and columns) can have children. Code blocks contain
  neither styles nor inline objects.
- **Keep DocxXML output stable.** After reader or writer changes,
  `crates/core/tests/fixtures/all-blocks.xml` must still round-trip byte for
  byte. Add the canonical representation of each new block type to this
  fixture.
- Use `Theme::*` semantic color tokens first, then the `theme::craft` scale
  (e.g. `c(craft::N300)`). Use a hex value only for a measured color and cite
  its source. Use `design::shadow` for shadows, picking the level from its
  ladder (docs/design/DESIGN_SYSTEM.md), and `ui::popover` / `ui::menu_row`
  for menus.
- New and migrated UI uses `crate::design` (`src/design/`): its components
  (`Button`, `Popover`, `MenuItem`, `Field`, `Switch`, `Dialog`…), tokens
  (`design::{color, chip, geo, shadow}`) and the one base radius `design::R`.
  Express states with `selected`, `disabled`, `destructive` rather than
  restyling hover. A missing value comes from shadcn (Nova for colour, Vega
  for size), not invented.
- Look for new icons in Nucleo UI Outline 18 first, to match the existing set.
  If none fits, draw one and mark it as project artwork in a comment at the top
  of the SVG. Update the list and counts in THIRD_PARTY.md when adding or
  removing icons. The Nucleo license allows up to 100 icons in an open-source
  project.
- The vendored Zed tree is a pinned upstream snapshot plus patches. After
  editing it, run the `save` command in `tools/vendor-sync` to record the patch
  and update vendor/PATCHES.md. A failed `check` indicates unrecorded changes.
- The stored form is the Markdown file itself. Settings records may gain
  fields; add `#[serde(default)]` to them so older ones still load.

## The single-file host

- `src/single.rs` owns the window: it opens a Markdown file, creates the
  editor, saves it in place and saves a copy elsewhere. Keep it free of library
  concepts.
- Save through `markdown::write_file_with` with the file's folder as the base
  and its current text as `original`; that keeps the front matter and the
  formatting of unchanged blocks.
- Relative images and links resolve from the file's own folder. Pasted images
  go beside it (`.assets/`), because `Store::active_dir` follows the open file.

## Before committing

```sh
scripts/check.sh        # release tests and clippy on all targets with zero warnings
```

Run `cargo test --workspace` for a quick pass; `cargo clippy --all-targets -- -D
warnings` must stay clean. On Windows, build from a Visual Studio developer
shell (or put the SDK's `rc.exe` and MSVC's `link.exe` on `PATH`).

Create commits only when the user explicitly requests one.

## Protect user data

- MarkView opens the file it is given and never creates or modifies a Quiet.md
  library. Never touch `~/Documents/Quiet.md` or any other application's files.
- Use a temporary file and a temporary `QUIET_MD_HOME` for tests.
- Leave no test app running. When terminating a process, match only a binary
  built from this repository.

## Environment

- The shell here is Git Bash on Windows. Quote glob arguments such as
  `'--include=*.rs'` because unmatched globs raise errors.
- `grep` may resolve to ugrep; use `grep -r` with explicit paths.
