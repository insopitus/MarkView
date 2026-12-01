//! A single Markdown file in the window: the editor alone, no library, sidebar,
//! folder tree or version history. Files are read and written as Markdown where
//! they are, and relative images and links keep working.

use crate::editor::keymap as k;
use crate::editor::view::{Editor, EditorEvent};
use crate::settings::tr;
use crate::ui::{TipExt as _, TitleBarExt as _};
use gpui::{prelude::FluentBuilder, *};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;
use web_time::Instant;

actions!(single, [
    OpenMarkdown,
    SaveFile,
    SaveFileAs,
    ReadMode,
    EditMode,
    FindInDoc,
    ReplaceInDoc,
    ZoomIn,
    ZoomOut,
    ZoomReset,
    ToggleDarkMode,
    ToggleSidebar,
    CloseWindow,
    QuitApp,
    MinimizeWindow,
    ZoomWindow,
    FullScreen,
]);

/// 自动保存 waits for this pause in typing, but never longer than
/// `SAVE_MAX_DELAY` after the oldest change not yet on disk.
const SAVE_DELAY: Duration = Duration::from_millis(500);
const SAVE_MAX_DELAY: Duration = Duration::from_secs(2);

/// Files the system hands over before a window exists (the command line, the
/// Finder, a file manager). A Markdown file opens; anything else is ignored.
static PENDING: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

fn push(path: PathBuf) {
    if crate::files::is_markdown_path(&path) && path.is_file() { PENDING.lock().unwrap().push(path); }
}

/// The Markdown files the command line names.
pub fn queue_args() {
    for arg in std::env::args_os().skip(1).filter_map(|a| a.into_string().ok()) {
        match arg.strip_prefix("file://") {
            Some(rest) => push(PathBuf::from(fdl_core::markdown::percent_decode(rest.trim_end_matches('/')))),
            None => push(PathBuf::from(arg)),
        }
    }
}

/// The system's Open With, a double click and the like.
pub fn queue_urls(urls: Vec<String>) {
    for url in urls {
        match url.strip_prefix("file://") {
            Some(rest) => push(PathBuf::from(fdl_core::markdown::percent_decode(rest.trim_end_matches('/')))),
            None => push(PathBuf::from(url)),
        }
    }
}

pub fn take_pending() -> Vec<PathBuf> { std::mem::take(&mut *PENDING.lock().unwrap()) }

/// Hand queued files to the front window, opening one when there is none.
pub fn deliver(cx: &mut App) {
    cx.spawn(async move |cx| loop {
        cx.background_executor().timer(Duration::from_millis(250)).await;
        let paths = take_pending();
        if paths.is_empty() { continue }
        cx.update(|cx| {
            let target = cx.active_window().and_then(|w| w.downcast::<Single>())
                .or_else(|| cx.windows().into_iter().find_map(|w| w.downcast::<Single>()));
            match target {
                Some(handle) => {
                    let first = paths.into_iter().next();
                    if let Some(path) = first {
                        let _ = handle.update(cx, |s, window, cx| { window.activate_window(); s.open_path(path, window, cx); });
                    }
                }
                None => {
                    for p in paths { PENDING.lock().unwrap().push(p); }
                    crate::open_main_window(None, cx);
                }
            }
        });
    })
    .detach();
}

#[derive(Clone, Debug, PartialEq)]
pub enum Status {
    Idle,
    Saving,
    Saved,
    Failed(String),
}

pub struct Single {
    /// The file being edited; `None` until one is opened.
    file: Option<PathBuf>,
    /// The file's front matter, kept verbatim on save.
    front: String,
    editor: Option<Entity<Editor>>,
    editor_sub: Option<Subscription>,
    status: Status,
    unsaved: bool,
    dirty_since: Option<Instant>,
    save_task: Option<Task<()>>,
    reading: bool,
    /// The outline lives in the left sidebar, as the library's file tree did.
    sidebar_open: bool,
    outline_scroll: ScrollHandle,
    /// macOS 26: the Liquid Glass view behind the sidebar (`Theme::window`
    /// draws nothing there in the light). A no-op elsewhere.
    native_sidebar: crate::native_header::NativeSidebar,
    focus: FocusHandle,
}

impl Single {
    pub fn new(paths: Vec<PathBuf>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        let mut this = Self {
            file: None,
            front: String::new(),
            editor: None,
            editor_sub: None,
            status: Status::Idle,
            unsaved: false,
            dirty_since: None,
            save_task: None,
            reading: false,
            sidebar_open: true,
            outline_scroll: ScrollHandle::new(),
            native_sidebar: Default::default(),
            focus,
        };
        if let Some(path) = paths.into_iter().next() {
            this.open_path(path, window, cx);
        } else {
            window.focus(&this.focus, cx);
        }
        // A close from the window's own button saves first (and stays open if it can't).
        window.on_window_should_close(cx, |window, cx| match window.root::<Single>().flatten() {
            Some(root) => root.update(cx, |s, cx| s.write_quiet(cx)),
            None => true,
        });
        this
    }

    /// Opens `path` where it is. Anything that is not Markdown goes to the
    /// system's own program.
    pub fn open_path(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        if !crate::files::is_markdown_path(&path) {
            cx.open_with_system(&path);
            return;
        }
        if self.unsaved && !self.flush(window, cx) {
            return;
        }
        let text = match std::fs::read_to_string(&path) {
            Ok(t) => t,
            Err(err) => {
                self.toast(crate::design::ToastTone::Error, tr("打开文件失败", "Opening the file failed"), err.to_string(), window, cx);
                return;
            }
        };
        // Pasted pictures and inserted images land beside the file.
        if let Some(dir) = path.parent() {
            crate::store::Store::set_active_dir(dir);
        }
        let title = path.file_stem().and_then(|s| s.to_str()).unwrap_or_default().to_string();
        let front = crate::markdown::front_matter(&text).0.to_string();
        let doc = crate::markdown::parse_file(&text, &title, path.parent());
        let modified = std::fs::metadata(&path)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_millis() as u64);
        let editor = cx.new(|cx| {
            let mut e = Editor::new(doc, modified, Default::default(), window, cx);
            e.markdown = true;
            // The outline is drawn by the sidebar, not inside the page.
            e.hide_catalogue = true;
            e
        });
        let sub = cx.subscribe_in(&editor, window, |this, _, ev: &EditorEvent, window, cx| {
            if let Some(ed) = this.editor.clone() {
                this.on_editor_event(ed, ev, window, cx);
            }
        });
        self.editor = Some(editor.clone());
        self.editor_sub = Some(sub);
        self.file = Some(path.clone());
        self.front = front;
        self.status = Status::Saved;
        self.unsaved = false;
        self.dirty_since = None;
        self.reading = false;
        let focus = editor.read(cx).focus.clone();
        window.focus(&focus, cx);
        if let Some(name) = path.file_name().and_then(|s| s.to_str()) {
            window.set_window_title(&format!("{name} — MarkView"));
        }
        cx.notify();
    }

    fn on_editor_event(&mut self, ed: Entity<Editor>, ev: &EditorEvent, window: &mut Window, cx: &mut Context<Self>) {
        match ev {
            EditorEvent::Changed => {
                self.unsaved = true;
                self.schedule_save(window, cx);
            }
            EditorEvent::Save => {
                self.flush(window, cx);
            }
            EditorEvent::Mode(reading) => self.set_reading(*reading, window, cx),
            EditorEvent::OpenRelative(url) => {
                let url = url.clone();
                if let Some(path) = self.resolve_link(&url) {
                    // From inside the editor's own update: open once that finishes.
                    cx.defer_in(window, move |s, window, cx| s.open_path(path, window, cx));
                }
            }
            EditorEvent::OpenFile(path) => {
                let path = path.clone();
                cx.defer_in(window, move |s, window, cx| s.open_path(path, window, cx));
            }
            // Everything below belonged to the library the window no longer has.
            EditorEvent::Search(_)
            | EditorEvent::Catalogue(_)
            | EditorEvent::OpenDoc(_)
            | EditorEvent::OpenDocAt(..)
            | EditorEvent::HideRefs
            | EditorEvent::Info(_)
            | EditorEvent::Duplicate
            | EditorEvent::Leave
            | EditorEvent::HistoryEscape
            | EditorEvent::FocusEscape
            | EditorEvent::LibraryChanged => {}
        }
        let _ = ed;
    }

    fn set_reading(&mut self, reading: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.reading == reading {
            return;
        }
        self.reading = reading;
        if let Some(ed) = &self.editor {
            ed.update(cx, |e, cx| e.set_read_only(reading, cx));
            let focus = ed.read(cx).focus.clone();
            window.focus(&focus, cx);
        }
        cx.notify();
    }

    fn resolve_link(&self, url: &str) -> Option<PathBuf> {
        let source = self.file.as_ref()?;
        let (name, _anchor) = url.split_once('#').unwrap_or((url, ""));
        let name = name.strip_prefix("quiet-wiki:").unwrap_or(name);
        let name = crate::markdown::percent_decode(name);
        if name.is_empty() {
            return Some(source.clone());
        }
        let dir = source.parent()?;
        let path = dir.join(&name);
        if path.is_file() { Some(path) } else { None }
    }

    fn schedule_save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.status = Status::Saving;
        if !self.unsaved || self.dirty_since.is_none() {
            self.dirty_since = Some(Instant::now());
        }
        self.unsaved = true;
        let left = SAVE_MAX_DELAY.saturating_sub(self.dirty_since.map_or(Duration::ZERO, |t| t.elapsed()));
        let delay = SAVE_DELAY.min(left);
        self.save_task = Some(cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(delay).await;
            let _ = this.update(cx, |s, cx| { s.write(cx); });
        }));
        cx.notify();
    }

    /// Writes now, without waiting for the debounce. Returns whether the file
    /// on disk holds the document.
    pub fn flush(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        self.save_task = None;
        if !self.unsaved { return true }
        let ok = self.write(cx);
        if !ok && let Status::Failed(message) = &self.status {
            let message = message.clone();
            self.toast(crate::design::ToastTone::Error, tr("保存失败", "Saving failed"), message, window, cx);
        }
        cx.notify();
        ok
    }

    /// The write itself, for callers without a window (quitting).
    pub fn write_quiet(&mut self, cx: &mut Context<Self>) -> bool {
        self.save_task = None;
        if !self.unsaved { return true }
        self.write(cx)
    }

    fn write(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(path) = self.file.clone() else { return false };
        let Some(ed) = &self.editor else { return false };
        let doc = ed.read(cx).core.doc.clone();
        let original = std::fs::read_to_string(&path).ok();
        let export = crate::markdown::write_file_with(
            &doc,
            &self.front,
            &crate::markdown::Options { in_place: true, base: path.parent(), original: original.as_deref(), ..Default::default() },
        );
        if let Err(err) = std::fs::write(&path, export.text.as_bytes()) {
            self.status = Status::Failed(err.to_string());
            self.unsaved = true;
            cx.notify();
            return false;
        }
        // Pictures and attachments the file named elsewhere, beside it.
        if let Some(dir) = path.parent() {
            for (src, rel) in &export.files {
                let to = dir.join(rel);
                if !to.exists() {
                    if let Some(parent) = to.parent() { let _ = std::fs::create_dir_all(parent); }
                    let _ = std::fs::copy(src, &to);
                }
            }
        }
        self.status = Status::Saved;
        self.unsaved = false;
        self.dirty_since = None;
        cx.notify();
        true
    }

    fn save_as(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.editor.is_none() {
            return;
        }
        let dir = self.file.as_ref().and_then(|p| p.parent()).map(Path::to_path_buf)
            .or_else(dirs::document_dir)
            .unwrap_or_else(|| std::env::current_dir().unwrap_or_default());
        let name = self.file.as_ref().and_then(|p| p.file_name()).and_then(|n| n.to_str()).unwrap_or("untitled.md").to_string();
        let prompt = cx.prompt_for_new_path(&dir, Some(&name));
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(path))) = prompt.await {
                let _ = this.update_in(cx, |s, window, cx| s.save_into(path, window, cx));
            }
        })
        .detach();
    }

    fn save_into(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let path = if path.extension().is_none() { path.with_extension("md") } else { path };
        let name = path.file_stem().and_then(|s| s.to_str()).unwrap_or_default().to_string();
        if let Some(ed) = &self.editor {
            ed.update(cx, |e, cx| { e.core.doc.title = crate::model::RichText::plain(&name); cx.notify(); });
        }
        self.file = Some(path.clone());
        self.front.clear();
        if let Some(name) = path.file_name().and_then(|s| s.to_str()) {
            window.set_window_title(&format!("{name} — MarkView"));
        }
        self.unsaved = true;
        self.flush(window, cx);
    }

    fn pick_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let extensions = crate::files::MARKDOWN_EXTS.iter().map(|e| SharedString::from(*e)).collect();
        let prompt = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(tr("打开", "Open").into()),
            extensions: Some(extensions),
        });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(paths))) = prompt.await && let Some(path) = paths.into_iter().next() {
                let _ = this.update_in(cx, |s, window, cx| s.open_path(path, window, cx));
            }
        })
        .detach();
    }

    fn toast(&self, tone: crate::design::ToastTone, title: &str, message: String, window: &mut Window, cx: &mut Context<Self>) {
        crate::design::toast::show(window.window_handle(), crate::design::Toast::new(tone, title).description(message), cx);
    }

    fn zoom(&mut self, up: Option<bool>, cx: &mut Context<Self>) {
        let body = crate::themes::active().num("page.size");
        let prefs = crate::settings::prefs();
        let pt = crate::themes::doc_size_pt(&prefs.doc_size, body);
        let next = match up { Some(up) => crate::themes::doc_zoom_step(pt, body, up), None => body };
        if next == pt {
            return;
        }
        if let Some(ed) = &self.editor {
            ed.update(cx, |e, _| e.hold_position(next / pt));
        }
        let mut p = prefs;
        p.doc_size = crate::themes::doc_pref_for(next, body);
        let _ = crate::settings::save(&p);
        crate::settings::load();
        crate::themes::load(&crate::settings::prefs().theme_id(), false, || cx.text_system().all_font_names());
        let pct = (next / body * 100.).round() as u32;
        if let Some(ed) = &self.editor {
            ed.update(cx, |e, cx| { e.refresh_theme(); e.show_zoom_badge(pct, cx); });
        }
        cx.notify();
    }

    fn toggle_dark(&mut self, cx: &mut Context<Self>) {
        let mut p = crate::settings::prefs();
        p.appearance = if crate::theme::dark() { "light".into() } else { "dark".into() };
        let _ = crate::settings::save(&p);
        crate::settings::apply_appearance(&p.appearance);
        crate::settings::sync_dark(cx);
        crate::themes::load(&crate::settings::prefs().theme_id(), false, || cx.text_system().all_font_names());
        if let Some(ed) = &self.editor {
            ed.update(cx, |e, cx| { e.refresh_theme(); cx.notify(); });
        }
        cx.notify();
    }

    fn name(&self) -> SharedString {
        self.file.as_ref().and_then(|p| p.file_name()).and_then(|n| n.to_str()).map_or(tr("未命名", "Untitled").into(), |n| n.into())
    }

    fn status_text(&self) -> SharedString {
        match &self.status {
            Status::Idle => String::new().into(),
            Status::Saving => tr("保存中…", "Saving…").into(),
            Status::Saved => tr("已保存", "Saved").into(),
            Status::Failed(_) => tr("保存失败", "Saving failed").into(),
        }
    }

    fn top_bar(&self, cx: &mut Context<Self>) -> AnyElement {
        let g = crate::design::geo();
        let left = if self.sidebar_open && self.editor.is_some() { 18. } else { crate::theme::TRAFFIC_LIGHTS_W };
        let right = if cfg!(any(target_os = "windows", target_os = "linux")) { crate::ui::WINDOW_CONTROLS_W + 8. } else { 8. };
        let failed = matches!(self.status, Status::Failed(_));
        div()
            .h(px(crate::layout::HEADER_H))
            .flex_none()
            .flex()
            .items_center()
            .pl(px(left))
            .pr(px(right))
            .gap(px(10.))
            .when(self.editor.is_some() && !self.sidebar_open, |d| {
                d.child(
                    crate::ui::header_icon("open-outline", "catalogue-list")
                        .ml(px(4.))
                        .tip(tr("展开大纲", "Show outline"), Some(crate::shortcuts::hint("single::ToggleSidebar", "⌘ + ]")))
                        .on_click(cx.listener(|s, _, _, cx| {
                            s.sidebar_open = true;
                            cx.notify();
                        })),
                )
                .child(div().mx(px(12.)).w(px(1.)).h(px(16.)).bg(crate::design::color::border()))
            })
            .child(div().max_w(px(420.)).overflow_hidden().whitespace_nowrap().text_ellipsis()
                .text_size(px(g.text)).font_weight(FontWeight::SEMIBOLD).text_color(crate::design::color::foreground())
                .child(self.name()))
            .child(div().flex_none().text_size(px(g.text_xs)).text_color(if failed { crate::design::color::destructive() } else { crate::design::color::muted_foreground() })
                .child(self.status_text()))
            .child(div().flex_1().h_full().title_bar())
            .child(self.icon_button("open-file", "folder-open", tr("打开 Markdown 文件", "Open Markdown File"), cx, |s, window, cx| s.pick_file(window, cx)))
            .child(self.icon_button("save-file", "save", tr("保存", "Save"), cx, |s, window, cx| { s.flush(window, cx); }))
            .child(self.icon_button("read-edit", if self.reading { "pen-line" } else { "eye-open" }, if self.reading { tr("编辑模式", "Edit mode") } else { tr("阅读模式", "Reading mode") }, cx, |s, window, cx| s.set_reading(!s.reading, window, cx)))
            .into_any_element()
    }

    fn icon_button(
        &self,
        id: &'static str,
        icon: &'static str,
        tip: &str,
        cx: &mut Context<Self>,
        run: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> AnyElement {
        use crate::ui::TipExt;
        crate::design::Button::ghost(id)
            .sized(crate::design::ButtonSize::Tool)
            .icon(icon)
            .tip(tip, None)
            .on_click(cx.listener(move |s, _, window, cx| run(s, window, cx)))
            .into_any_element()
    }

    /// The outline sidebar: the old library sidebar's surface, rows and header,
    /// now holding the document's headings.
    fn outline_sidebar(&self, cx: &mut Context<Self>) -> AnyElement {
        let (entries, active) = match &self.editor {
            Some(ed) => { let e = ed.read(cx); (e.outline_entries(), e.outline_active()) }
            None => (std::rc::Rc::new(Vec::new()), None),
        };
        let g = crate::design::geo();
        let mut rows = div().flex().flex_col().gap(px(g.sidebar_gap));
        for entry in entries.iter() {
            let id = entry.id;
            let selected = active == Some(id);
            let indent = 14. + entry.level.saturating_sub(1) as f32 * 14.;
            rows = rows.child(
                div()
                    .id(SharedString::from(format!("outline-{}", id.0)))
                    .h(px(30.))
                    .flex()
                    .items_center()
                    .pl(px(indent))
                    .pr(px(10.))
                    .rounded(px(crate::layout::ROW_R))
                    .cursor_pointer()
                    .when(selected, |d| d.bg(crate::theme::Theme::sidebar_selected()))
                    .when(!selected, |d| d.hover(|s| s.bg(crate::theme::Theme::sidebar_hover())))
                    .child(
                        div()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_size(px(crate::theme::ui_font()))
                            .text_color(if selected { crate::theme::Theme::sidebar_text_on() } else { crate::theme::Theme::sidebar_text() })
                            .child(entry.text.clone()),
                    )
                    .on_click(cx.listener(move |s, _, _, cx| {
                        if let Some(ed) = &s.editor {
                            ed.update(cx, |e, cx| e.jump_to_heading(id, cx));
                        }
                    })),
            );
        }
        let empty = entries.is_empty();
        div()
            .id("outline-sidebar")
            .w(px(crate::theme::SIDEBAR_WIDTH))
            .flex_none()
            .h_full()
            .flex()
            .flex_col()
            .child(
                div()
                    .h(px(crate::layout::HEADER_H))
                    .flex_none()
                    .flex()
                    .items_center()
                    .pl(px(crate::theme::TRAFFIC_LIGHTS_W))
                    .pr(px(18.))
                    .title_bar()
                    .child(div().flex_1())
                    .child(
                        crate::ui::header_icon("collapse-outline", "catalogue-collapse")
                            .tip(tr("收起大纲", "Hide outline"), Some(crate::shortcuts::hint("single::ToggleSidebar", "⌘ + ]")))
                            .on_click(cx.listener(|s, _, _, cx| {
                                s.sidebar_open = false;
                                cx.notify();
                            })),
                    ),
            )
            .child(
                div()
                    .id("outline-body")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(&self.outline_scroll)
                    .px(px(10.))
                    .pb(px(12.))
                    .child(
                        div()
                            .h(px(34.))
                            .flex()
                            .items_center()
                            .px(px(14.))
                            .text_size(px(crate::theme::ui_font_small()))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(crate::theme::Theme::sidebar_section())
                            .child(tr("大纲", "Outline")),
                    )
                    .children(empty.then(|| {
                        div()
                            .px(px(14.))
                            .py(px(10.))
                            .text_size(px(crate::theme::ui_font()))
                            .text_color(crate::theme::Theme::sidebar_text())
                            .child(tr("没有标题", "No headings"))
                            .into_any_element()
                    }))
                    .child(rows)
                    .child(crate::design::scroll::bar("outline-body", &self.outline_scroll, 0.)),
            )
            .into_any_element()
    }

    fn welcome(&self, cx: &mut Context<Self>) -> AnyElement {
        div()
            .flex_1()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(14.))
            .child(div().text_size(px(28.)).font_weight(FontWeight::SEMIBOLD).text_color(crate::design::color::foreground()).child("MarkView"))
            .child(div().text_size(px(14.)).text_color(crate::design::color::muted_foreground())
                .child(tr("打开一个 Markdown 文件开始阅读或编辑", "Open a Markdown file to read or edit it")))
            .child(
                crate::design::Button::primary("open-welcome")
                    .label(tr("打开 Markdown 文件…", "Open Markdown File…"))
                    .icon("folder-open")
                    .on_click(cx.listener(|s, _, window, cx| s.pick_file(window, cx))),
            )
            .into_any_element()
    }
}

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("cmd-o", OpenMarkdown, None),
        KeyBinding::new("cmd-s", SaveFile, None),
        KeyBinding::new("cmd-shift-s", SaveFileAs, None),
        KeyBinding::new("cmd-f", FindInDoc, None),
        KeyBinding::new("cmd-shift-h", ReplaceInDoc, None),
        KeyBinding::new("ctrl-alt-e", EditMode, None),
        KeyBinding::new("ctrl-alt-v", ReadMode, None),
        KeyBinding::new("cmd-w", CloseWindow, None),
        KeyBinding::new("cmd-q", QuitApp, None),
        KeyBinding::new("cmd-=", ZoomIn, None),
        KeyBinding::new("cmd-+", ZoomIn, None),
        KeyBinding::new("cmd--", ZoomOut, None),
        KeyBinding::new("cmd-0", ZoomReset, None),
        KeyBinding::new("cmd-shift-d", ToggleDarkMode, None),
        KeyBinding::new("ctrl-cmd-d", ToggleDarkMode, None),
        KeyBinding::new("cmd-]", ToggleSidebar, None),
        KeyBinding::new("cmd-\\", ToggleSidebar, None),
        KeyBinding::new("f11", FullScreen, None),
    ]);
}

pub fn set_menus(cx: &mut App) { cx.set_menus(menu_bar()); }

fn menu_bar() -> Vec<Menu> {
    use gpui::{Menu, MenuItem, OsAction};
    vec![
        Menu {
            name: tr("文件", "File").into(),
            items: vec![
                MenuItem::action(tr("打开 Markdown 文件…", "Open Markdown File…"), OpenMarkdown),
                MenuItem::separator(),
                MenuItem::action(tr("保存", "Save"), SaveFile),
                MenuItem::action(tr("另存为…", "Save As…"), SaveFileAs),
                MenuItem::separator(),
                MenuItem::action(tr("关闭窗口", "Close Window"), CloseWindow),
                MenuItem::action(tr("退出", "Quit"), QuitApp),
            ],
            disabled: false,
        },
        Menu {
            name: tr("编辑", "Edit").into(),
            items: vec![
                MenuItem::os_action(tr("撤销", "Undo"), k::Undo, OsAction::Undo),
                MenuItem::os_action(tr("重做", "Redo"), k::Redo, OsAction::Redo),
                MenuItem::separator(),
                MenuItem::os_action(tr("剪切", "Cut"), k::Cut, OsAction::Cut),
                MenuItem::os_action(tr("拷贝", "Copy"), k::Copy, OsAction::Copy),
                MenuItem::os_action(tr("粘贴", "Paste"), k::Paste, OsAction::Paste),
                MenuItem::os_action(tr("全选", "Select All"), k::SelectAll, OsAction::SelectAll),
                MenuItem::separator(),
                MenuItem::action(tr("查找", "Find"), FindInDoc),
                MenuItem::action(tr("替换", "Replace"), ReplaceInDoc),
            ],
            disabled: false,
        },
        Menu {
            name: tr("格式", "Format").into(),
            items: vec![
                MenuItem::action(tr("粗体", "Bold"), k::Bold),
                MenuItem::action(tr("斜体", "Italic"), k::Italic),
                MenuItem::action(tr("删除线", "Strikethrough"), k::Strike),
                MenuItem::action(tr("行内代码", "Inline code"), k::InlineCode),
                MenuItem::separator(),
                MenuItem::submenu(Menu {
                    name: tr("转换为", "Turn into").into(),
                    items: vec![
                        MenuItem::action(tr("正文", "Text"), k::TurnText),
                        MenuItem::action(tr("一级标题", "Heading 1"), k::TurnH1),
                        MenuItem::action(tr("二级标题", "Heading 2"), k::TurnH2),
                        MenuItem::action(tr("三级标题", "Heading 3"), k::TurnH3),
                        MenuItem::action(tr("无序列表", "Bulleted list"), k::TurnBullet),
                        MenuItem::action(tr("有序列表", "Numbered list"), k::TurnOrdered),
                        MenuItem::action(tr("任务", "Task"), k::TurnTodo),
                        MenuItem::action(tr("引用", "Quote"), k::TurnQuote),
                        MenuItem::action(tr("代码块", "Code block"), k::TurnCode),
                    ],
                    disabled: false,
                }),
                MenuItem::separator(),
                MenuItem::action(tr("链接", "Link"), k::Link),
                MenuItem::action(tr("表格", "Table"), k::InsertTable),
                MenuItem::action(tr("分隔线", "Divider"), k::InsertDivider),
            ],
            disabled: false,
        },
        Menu {
            name: tr("显示", "View").into(),
            items: vec![
                MenuItem::action(tr("编辑模式", "Edit mode"), EditMode),
                MenuItem::action(tr("阅读模式", "Reading mode"), ReadMode),
                MenuItem::separator(),
                MenuItem::action(tr("放大", "Zoom In"), ZoomIn),
                MenuItem::action(tr("缩小", "Zoom Out"), ZoomOut),
                MenuItem::action(tr("实际大小", "Actual Size"), ZoomReset),
                MenuItem::separator(),
                MenuItem::action(tr("显示 / 隐藏大纲", "Show / Hide Outline"), ToggleSidebar),
                MenuItem::action(tr("切换深色 / 浅色", "Toggle Dark Mode"), ToggleDarkMode),
            ],
            disabled: false,
        },
        Menu {
            name: tr("窗口", "Window").into(),
            items: vec![
                MenuItem::action(tr("最小化", "Minimize"), MinimizeWindow),
                MenuItem::action(tr("缩放", "Zoom"), ZoomWindow),
                MenuItem::action(tr("进入 / 退出全屏幕", "Enter / Exit Full Screen"), FullScreen),
            ],
            disabled: false,
        },
    ]
}

impl Render for Single {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let toast = crate::design::toast::toaster(window, cx);
        let controls = crate::ui::window_controls(window);
        // Full screen has no desktop behind it: the sidebar is a solid colour there.
        crate::theme::set_fullscreen(window.is_fullscreen());
        let show_sidebar = self.sidebar_open && self.editor.is_some();
        // macOS 26's own glass for the sidebar; other platforms draw it in GPUI.
        self.native_sidebar.sync(if show_sidebar && !crate::theme::fullscreen() { crate::theme::SIDEBAR_WIDTH } else { 0. }, window);
        let body = match &self.editor {
            Some(ed) => div().flex_1().min_h_0().child(ed.clone()).into_any_element(),
            None => self.welcome(cx),
        };
        // The page is opaque; the window (and so the sidebar) shows the blurred desktop.
        let main = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .bg(crate::editor_theme::Theme::bg_body())
            .child(self.top_bar(cx))
            .child(body);
        div()
            .id("markview")
            .key_context("MarkView")
            .track_focus(&self.focus)
            .size_full()
            .flex()
            .bg(crate::theme::Theme::window())
            .text_color(crate::theme::Theme::text())
            .font_family(crate::theme::ui_family())
            .on_action(cx.listener(|s, _: &OpenMarkdown, window, cx| s.pick_file(window, cx)))
            .on_action(cx.listener(|s, _: &SaveFile, window, cx| { s.flush(window, cx); }))
            .on_action(cx.listener(|s, _: &SaveFileAs, window, cx| s.save_as(window, cx)))
            .on_action(cx.listener(|s, _: &ReadMode, window, cx| s.set_reading(true, window, cx)))
            .on_action(cx.listener(|s, _: &EditMode, window, cx| s.set_reading(false, window, cx)))
            .on_action(cx.listener(|s, _: &FindInDoc, window, cx| {
                if let Some(ed) = &s.editor { ed.update(cx, |e, cx| e.open_find(false, window, cx)); }
            }))
            .on_action(cx.listener(|s, _: &ReplaceInDoc, window, cx| {
                if let Some(ed) = &s.editor { ed.update(cx, |e, cx| e.open_find(!s.reading, window, cx)); }
            }))
            .on_action(cx.listener(|s, _: &ZoomIn, _, cx| s.zoom(Some(true), cx)))
            .on_action(cx.listener(|s, _: &ZoomOut, _, cx| s.zoom(Some(false), cx)))
            .on_action(cx.listener(|s, _: &ZoomReset, _, cx| s.zoom(None, cx)))
            .on_action(cx.listener(|s, _: &ToggleDarkMode, _, cx| s.toggle_dark(cx)))
            .on_action(cx.listener(|s, _: &ToggleSidebar, _, cx| {
                s.sidebar_open = !s.sidebar_open;
                cx.notify();
            }))
            .on_action(cx.listener(|s, _: &CloseWindow, window, cx| { if s.flush(window, cx) { window.remove_window(); } }))
            .on_action(cx.listener(|_, _: &MinimizeWindow, window, _| window.minimize_window()))
            .on_action(cx.listener(|_, _: &ZoomWindow, window, _| window.zoom_window()))
            .on_action(cx.listener(|_, _: &FullScreen, window, _| window.toggle_fullscreen()))
            .on_action(cx.listener(|_, _: &QuitApp, _, cx| {
                let handles: Vec<_> = cx.windows().into_iter().filter_map(|w| w.downcast::<Single>()).collect();
                let saved = handles.into_iter().all(|handle| handle.update(cx, |s, _, cx| s.write_quiet(cx)).unwrap_or(false));
                if saved { cx.quit(); }
            }))
            .when(show_sidebar, |d| d.child(self.outline_sidebar(cx)))
            .child(main)
            .children(controls)
            .children(toast)
    }
}
