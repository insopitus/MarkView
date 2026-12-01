# Storage format

MarkView keeps one Markdown file where it is. There is no library, index or
application data beside it: the file is the only saved form, and its folder is
the base for relative links and `.assets/`. The block format inside the editor
is still DocxXML (`crates/core/src/docxml.rs`).

## Markdown files

A Markdown page is written as standard Markdown (`markdown::write_file`): one block after another, a blank line between them. A file is not rewritten while what it says is unchanged, and blocks that did not change keep their lines as they are on disk. Some things a reader drops are written so that they read back as typed:

- **An empty paragraph** is a line holding only `&nbsp;` (`markdown::BLANK`): a blank line only separates blocks, and Obsidian, Typora and GitHub show this line as an empty one. A file's own `&nbsp;` lines read as empty paragraphs too. Empty paragraphs at the very end are not written: they show nothing, and the editor adds one when you click below the text.
- **Spaces at the end of a line** (and a paragraph of only spaces, a no-break space, a tab) keep the last one as a character reference: `  &#32;` for three spaces, `&#160;`. Spaces at the start of a line are written as they are and read as they are.
- **A line break inside a block** (Shift + Enter) is `<br>`; `<br/>` and `<br />` read the same.
- **Text that would read as one of these** is escaped: a paragraph saying `&nbsp;` is `\&nbsp;`, `&#32;` in text is `\&#32;`, `<br>` is `\<br>`.

Reading, `&#…;` and `&#x…;` anywhere in a line are the characters they name.

- Document links are relative to the current file. DocxXML uses `<cite type="doc" href="../Work/Weekly report.xml">` and Markdown uses standard links. The reader still accepts legacy `doc-id` links.
- A Markdown footnote reference `[^1]` is the inline object `<footnote-ref id="1"/>` (drawn as a superscript); its definition line `[^1]: …` stays an ordinary paragraph. Both are written back to Markdown unescaped.
- A Markdown callout `> [!tip]+ Title` is a `<callout>` whose `md-type` keeps the type as written and its folding sign (`tip+`); its title is the first paragraph, in bold. It is written back to Markdown the same way, an unknown type included.
- **Every path the app writes is relative and uses `/`, on every system.** Relative names are taken from the file's own folder, as Obsidian, Typora and GitHub read them: `.assets/x.png` from the top, `../.assets/x.png` from a folder. A `\` in a relative source is taken as a separator when no file has the name as written (a note written on Windows). A file outside the file's folder keeps its absolute path, as written. A picture written by another system as an absolute path is looked for under this folder's `.assets/` (the part after the path's last `assets` / `.assets` folder).
- Plain links to files, such as `[Report](attachments/Report.pdf)` or `[Weekly report](../Work/Weekly%20report.md)` in Markdown and `<a href>` in DocxXML, are relative to the current file. Clicking one opens a Markdown file in the app and another file in its system app.

`fdl_core::paths` holds the one set of functions for this: `portable` /
`portable_in` write a path relative to a folder, and `resolve` reads one back,
taking either `/` or `\`.

## DocxXML

DocxXML is Feishu/Lark's XML document format. The canonical representation of every block appears in `crates/core/tests/fixtures/all-blocks.xml`. The `fixture_round_trips` test requires byte-for-byte equality after reading and writing it.

### Writing

- Write each top-level block on its own line. Start children on new lines with two spaces of indentation per level.
- Write blocks inside table cells on a single line without indentation. Encode content newlines (such as lines of code) as `&#10;` to distinguish them from formatting.
- An empty list item with a child paragraph starts with `<li><p></p>…`. Without the empty paragraph, the reader merges the child paragraph into the list item.
- Use `folded="true"` for folded blocks. Store the icon and cover on `<title icon=… cover=… cover-x=… cover-y=…>`.

### Reading

- Discard only source formatting whitespace: a newline with indentation, and spaces or tabs before nested blocks. Other whitespace is content, including the space in `<p> </p>`.
- Preserve unrecognized elements verbatim on output. Unknown block-level elements become `BlockKind::Raw`.
- Each inline object (formula, file, button, date reminder, document mention or unknown inline element) occupies one U+FFFC in the text. Its style run holds `Inline { kind, xml }`. The reader parses `kind` once for display and export. The writer emits the original `xml` verbatim, preserving unknown attributes.
- When creating or editing an object, the editor uses `docxml::to_inline` to build canonical XML and read it back, keeping both fields consistent across saves.

### Local extensions

These constructs extend DocxXML. Other tools may treat them as unknown elements or attributes.

- `<countdown duration start-time notify color timing/>` stores a countdown. Cloud countdowns are widgets outside DocxXML.
- A Mermaid diagram is a code block, `<pre lang="mermaid"><code>…</code></pre>`, so its source survives in any tool and Markdown export writes a ```` ```mermaid ```` fence. MarkView shows it as a code block for now; `view="code"` (the block shows its code rather than a diagram) is read and written unchanged, for a future renderer.
- `<time … is-whole-day="true">` stores an all-day reminder. The model has `isWholeDay`, but the original XML has no equivalent attribute. Without it, a reminder at 23:59 local time also counts as all-day.
- Local images and attachments use `path="…"` where the cloud uses `token` / `href`. A video or file is represented by `<figure><source path=… name=…/></figure>`.
- An embedded whiteboard uses `<whiteboard type="excalidraw" height="360">{"elements":[…],"files":{…}}</whiteboard>`. Its body is XML-escaped scene JSON with one element per line, stable key order (`board/json.rs`) and deleted elements omitted. The height is the on-page height. On read, `board/restore.rs` repairs the scene. Unreadable JSON and other types (e.g. Feishu's `type="blank"`) are preserved verbatim as unknown elements.

### Known limitations

- A block with nested children inside a table cell loses trailing spaces or tabs in its text on read. Older versions wrote indentation inside cells, so the reader discards whitespace before nested blocks. The fuzzer applies the same normalization (`trim_before_nested`) in `round_trip`.
- If a block that cannot nest (e.g. code, divider or image) has children in memory, the writer drops them. The editor enforces the [structural invariants](ARCHITECTURE.md) that prevent this.

## Save failures and recovery

Each write uses a unique temporary file in the destination directory, syncs the file before renaming and also syncs the parent directory on Unix. If another program has changed the file on disk since it was read, the app keeps that version and offers to reload it or save a copy instead of overwriting it.

Markdown copies assets a file references into its folder's `.assets/` and counts missing, rejected or oversized assets (256 MiB each) in the export warnings.
