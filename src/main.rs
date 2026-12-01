#![recursion_limit = "512"]
#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
// This fork is a single-file Markdown editor. The library, workspace, sidebar
// and version-history UI are gone; a few helpers that only they used still sit
// beside the editor's own code and can be trimmed as the fork settles.
#![allow(dead_code)]

pub(crate) const APP_ID: &str = "com.s1dashu.quietmd";

mod anim;
mod files;
mod layout;
#[cfg(unix)]
mod big_alloc;
mod board;
#[cfg(unix)]
#[global_allocator]
static ALLOC: big_alloc::Alloc = big_alloc::Alloc;
mod assets;
mod clipboard;
/// The scripted-run hooks the editor keeps; this build has no script driver.
mod devtools {
    pub static RENDER_NS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    pub fn scripted() -> bool { false }
    pub fn start(_: &mut gpui::Window, _: &mut gpui::App) {}
    pub fn opened(_: &mut gpui::Window, _: &mut gpui::App) {}
    pub fn take_pick() -> Option<Vec<std::path::PathBuf>> { None }
    pub fn file_drag() -> bool { false }
    pub fn rows_begin(_: &gpui::Window) {}
    pub fn row_probe(_: impl Into<gpui::SharedString>) -> Option<gpui::AnyElement> { None }
    pub fn anchor_probe(_: impl Into<gpui::SharedString>) -> Option<gpui::AnyElement> { None }
    pub fn frame_begin() {}
    pub fn frame_probe() -> Option<gpui::AnyElement> { None }
    pub fn span(_: &'static str) -> Option<()> { None }
}
mod design;
mod editor;
mod highlight;
mod input;
mod logging;
#[cfg(target_os = "macos")]
mod native_header;
#[cfg(not(target_os = "macos"))]
#[path = "native_header_fallback.rs"]
mod native_header;
mod settings;
mod table;
mod l10n;
mod themes;
mod fonts;
mod font_classes;
mod font_downloads;
mod single;
mod shortcuts;
#[allow(dead_code, unused_imports)]
mod feishu_theme;
#[allow(dead_code, unused_imports)]
mod editor_theme;
#[allow(dead_code, unused_imports)]
mod editor_ui;
mod theme;
mod ui;

use fdl_core::{docxml, lang, markdown, model, palette, paste, store, time, whiteboard};

use gpui::*;

#[cfg(target_os = "macos")]
fn set_app_icon() {
    use objc::{class, msg_send, sel, sel_impl};
    use objc::runtime::Object;
    let Some(png) = crate::assets::get("app-icons/128x128@2x.png") else { return };
    unsafe {
        // A bundle with its own icon keeps it (the preview's has a dev ribbon);
        // only a bare binary (`cargo run`) borrows the app icon.
        let bundle: *mut Object = msg_send![class!(NSBundle), mainBundle];
        let key: *mut Object = msg_send![class!(NSString), stringWithUTF8String: c"CFBundleIconFile".as_ptr()];
        let own: *mut Object = msg_send![bundle, objectForInfoDictionaryKey: key];
        if !own.is_null() { return }
        let data: *mut Object = msg_send![class!(NSData), dataWithBytes:png.as_ptr() length:png.len()];
        let image: *mut Object = msg_send![class!(NSImage), alloc];
        let image: *mut Object = msg_send![image, initWithData:data];
        if !image.is_null() {
            // AppKit draws the icon into a bitmap at the image's size in points
            // and keeps it: the 1024 px PNG reads as 1024 pt, 2048² px (32 MB)
            // on a Retina screen. The Dock shows at most 256 pt.
            let _: () = msg_send![image, setSize: core_graphics::geometry::CGSize::new(256., 256.)];
            let app: *mut Object = msg_send![class!(NSApplication), sharedApplication];
            let _: () = msg_send![app, setApplicationIconImage:image];
            let _: () = msg_send![image, release];
        }
    }
}

/// The main window's options: at `at`, else at the remembered spot on its own
/// display, clamped into the work area.
pub(crate) fn main_window_options(scripted: bool, at: Option<Bounds<Pixels>>, cx: &mut App) -> WindowOptions {
    // Scripted dev runs must not steal keyboard focus from whatever the
    // user is typing into.
    let (display_id, mut bounds) = match at { Some(at) => (None, at), None => main_window_bounds(cx) };
    // A half-point origin (an odd leftover height) makes AppKit grow the
    // window by a point when it aligns the frame to pixels.
    bounds.origin = bounds.origin.map(|v| v.round());
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        // The frame is measured from that display's own top-left corner, so the
        // window has to be opened on it: anywhere else that number means
        // somewhere on another screen (#253).
        display_id,
        window_background: crate::theme::window_background(),
        app_id: Some(crate::APP_ID.into()),
        window_decorations: if cfg!(target_os = "linux") { Some(WindowDecorations::Client) } else { None },
        titlebar: Some(TitlebarOptions {
            title: Some("MarkView".into()),
            appears_transparent: cfg!(any(target_os = "macos", target_os = "windows")),
            traffic_light_position: Some(crate::layout::lights_at()),
        }),
        // The outline sidebar sits beside the page: both keep their width.
        window_min_size: Some(size(px(layout::DOC_MIN_W + crate::theme::SIDEBAR_WIDTH), px(480.))),
        // AppKit does not drag from the transparent title bar: the app marks its
        // own drag areas (ui::TitleBarExt) and moves the window itself.
        app_owns_titlebar_drag: true,
        focus: !scripted,
        ..Default::default()
    }
}

/// The first window: the middle of the main display, clamped into it.
fn main_window_bounds(cx: &App) -> (Option<DisplayId>, Bounds<Pixels>) {
    let wanted = size(px(1100.), px(760.));
    let Some(display) = cx.primary_display() else { return (None, Bounds { origin: point(px(0.), px(0.)), size: wanted }) };
    let usable = display.visible_bounds();
    let size = wanted.min(&usable.size);
    let origin = point(usable.origin.x + (usable.size.width - size.width) / 2., usable.origin.y + (usable.size.height - size.height) / 2.);
    (Some(display.id()), Bounds { origin, size })
}

/// The main window, at `at` or else the main display's middle.
pub(crate) fn open_main_window(at: Option<Bounds<Pixels>>, cx: &mut App) {
    let options = main_window_options(false, at, cx);
    cx.open_window(options, |window, cx| {
        devtools::start(window, cx);
        cx.new(|cx| single::Single::new(single::take_pending(), window, cx))
    })
    .expect("open window");
}

/// The menu bar, the main window, and files the system hands over later.
fn start(cx: &mut App) {
    single::set_menus(cx);
    open_main_window(None, cx);
    single::deliver(cx);
}

/// Fonts, keys, preferences and theme: the same for the desktop and the web build.
pub(crate) fn init_app(cx: &mut App) {
    // The editor and fields hide the pointer themselves while typing
    // (`pointer_hidden`); GPUI would also hide it for shortcuts.
    cx.set_cursor_hide_mode(CursorHideMode::Never);
    #[cfg(any(target_os = "linux", target_os = "freebsd"))]
    editor::emoji::load_font(cx);
    editor::math::load_fonts(cx);
    font_downloads::init(cx);
    board::fonts::load(cx);
    editor::image::init_pictures(cx);
    input::bind_keys(cx);
    editor::keymap::bind_keys(cx);
    editor::image::bind_keys(cx);
    board::bind_keys(cx);
    single::bind_keys(cx);
    settings::load();
    settings::apply_appearance(&settings::prefs().appearance);
    settings::sync_dark(cx);
    themes::load(&settings::prefs().theme_id(), false, || cx.text_system().all_font_names());
    settings::check_fonts(cx);
}

fn main() {
    logging::init();
    // Markdown files named on the command line, and the system's Open With.
    single::queue_args();
    let app = gpui_platform::application().with_assets(assets::Assets);
    app.on_open_urls(single::queue_urls);
    // Clicking the Dock icon with no window open brings the main window back.
    app.on_reopen(|cx| if cx.windows().is_empty() { open_main_window(None, cx); });
    app.run(move |cx: &mut App| {
        #[cfg(target_os = "macos")]
        set_app_icon();
        init_app(cx);
        start(cx);
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        cx.activate(true);
    });
}
