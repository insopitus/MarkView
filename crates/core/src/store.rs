//! The paths a single-file editor needs: where settings live, where pasted
//! images go, and how a document names a picture or an attachment. The library
//! index, folders, trash, versions and sync are not part of this build.

use crate::vfs::PathExt as _;
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::RwLock;

#[path = "layout.rs"] mod layout;
pub use layout::{file_name_for, file_link, relative, resolve};

/// The hidden folder holding pasted and inserted images and attachments.
pub const ASSETS: &str = ".assets";
/// The folder this build uses before a document names its own.
pub const DEFAULT_NAME: &str = "MarkView";

/// The folder a window is working in: the open document's folder, set by the
/// host. Before one is open, the default folder under Documents.
static ROOT: RwLock<Option<PathBuf>> = RwLock::new(None);

/// What a file holds, by its extension (`shown::LIBRARY_FILES`).
#[derive(Default, Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum DocKind {
    #[default]
    Doc,
    /// 画板: a `.excalidraw` file.
    Board,
    /// 数据表: a `.sqlite` file.
    Table,
}

impl DocKind {
    pub fn is_doc(&self) -> bool { *self == DocKind::Doc }

    pub fn ext(self, markdown: bool) -> &'static str {
        match self {
            DocKind::Doc => if markdown { "md" } else { "xml" },
            DocKind::Board => "excalidraw",
            DocKind::Table => "sqlite",
        }
    }

    pub fn of_name(name: &str) -> Option<(DocKind, bool)> { crate::shown::kind_of_name(name) }
}

/// The 文档信息 row under the title: which items it shows and whether it is
/// hidden altogether.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct InfoRow {
    pub hidden: bool,
    pub created: bool,
    pub modified: bool,
}

impl Default for InfoRow {
    fn default() -> Self { InfoRow { hidden: false, created: false, modified: true } }
}

impl InfoRow {
    pub fn is_default(&self) -> bool { *self == Self::default() }
}

/// Three page widths: 默认 (820px column), 较宽 (1020px), 全宽.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PageWidth {
    #[default]
    Standard,
    Wide,
    Full,
}

impl PageWidth {
    /// Max width of the content column; `None` fills the page.
    pub fn max(self) -> Option<f32> {
        match self {
            PageWidth::Standard => Some(820.),
            PageWidth::Wide => Some(1020.),
            PageWidth::Full => None,
        }
    }
}

/// The paths of the open document's folder and this computer's settings.
pub struct Store;

impl Store {
    /// The folder of the document in front: pasted images go beside it and its
    /// 数据表 and 画板 files resolve against it.
    pub fn active_dir() -> PathBuf {
        if let Some(p) = ROOT.read().unwrap().clone() { return p }
        Self::legacy_dir()
    }

    /// Make `root` the folder `active_dir` names.
    pub fn set_active_dir(root: &Path) {
        let mut r = ROOT.write().unwrap();
        if r.as_deref() != Some(root) { *r = Some(root.to_path_buf()); }
    }

    /// 应用级 settings: this computer's, apart from the document.
    pub fn settings_dir() -> PathBuf {
        let d = match std::env::var_os("QUIET_MD_HOME") {
            Some(home) => PathBuf::from(home),
            None => dirs::data_local_dir().unwrap_or_else(crate::vfs::temp_dir).join("quiet-md").join("settings"),
        };
        let _ = crate::vfs::create_dir_all(&d);
        d
    }

    /// The default folder before a document is open.
    fn legacy_dir() -> PathBuf {
        std::env::var_os("QUIET_MD_HOME").map(PathBuf::from).unwrap_or_else(|| {
            dirs::document_dir().or_else(|| dirs::home_dir().map(|h| h.join("Documents")))
                .unwrap_or_else(|| PathBuf::from(".")).join(DEFAULT_NAME)
        })
    }

    /// Where images and attachments are in folder `root`.
    pub fn assets_in(root: &Path) -> PathBuf { root.join(ASSETS) }

    /// Where pasted / inserted images are copied.
    pub fn assets_dir() -> PathBuf {
        let d = Self::assets_in(&Self::active_dir());
        let _ = crate::vfs::create_dir_all(&d);
        d
    }
}

/// Image path for an image block source (only local files are displayed).
pub fn image_path(src: &str) -> Option<PathBuf> { image_path_in(&Store::active_dir(), src) }

pub fn image_path_in(root: &Path, src: &str) -> Option<PathBuf> {
    let p = crate::markdown::file_url(src).unwrap_or_else(|| PathBuf::from(src));
    if p.fs_is_absolute() { return Some(moved_asset(root, &p).unwrap_or(p)) }
    // Another system's absolute path: the same file in this folder's images folder.
    if crate::paths::is_absolute_anywhere(src) { return in_assets(root, src) }
    // Relative (`.assets/…`, either separator); not a URI or a cloud token.
    (!src.is_empty() && !src.contains(':') && src.contains(['/', '\\'])).then(|| crate::paths::resolve(src, root))
}

/// An image kept under this folder's assets: an absolute path that moved with
/// it still finds its file.
fn moved_asset(root: &Path, p: &Path) -> Option<PathBuf> {
    if p.fs_exists() { return None }
    in_assets(root, &p.to_string_lossy())
}

fn in_assets(root: &Path, written: &str) -> Option<PathBuf> {
    let parts: Vec<&str> = crate::paths::parts(written).collect();
    let dir = Store::assets_in(root);
    (0..parts.len()).rev().filter(|&i| matches!(parts[i], "assets" | ".assets")).find_map(|i| {
        let rest = &parts[i + 1..];
        if rest.is_empty() || rest.contains(&"..") { return None }
        Some(rest.iter().fold(dir.clone(), |p, s| p.join(s))).filter(|q| q.fs_exists())
    })
}

/// Export only files belonging to this folder, including after symlink resolution.
pub fn export_path(src: &str) -> Option<PathBuf> { export_path_in(&Store::active_dir(), src) }

pub fn export_path_in(root: &Path, src: &str) -> Option<PathBuf> {
    let root = root.fs_canonicalize().ok()?;
    let url = crate::markdown::file_url(src);
    let raw = url.as_deref().unwrap_or(std::path::Path::new(src));
    let path = if raw.fs_is_absolute() { moved_asset(&root, raw).unwrap_or_else(|| raw.to_path_buf()) } else { root.join(raw) }.fs_canonicalize().ok()?;
    (path.starts_with(root) && path.fs_is_file()).then_some(path)
}

pub const EXPORT_FILE_LIMIT: u64 = 256 * 1024 * 1024;

/// Bound the actual read as well as metadata: files can grow after inspection.
pub fn read_bounded(path: &Path, limit: u64) -> Result<Vec<u8>> {
    use std::io::Read;
    let file = crate::vfs::File::open(path)?;
    anyhow::ensure!(file.metadata()?.len() <= limit, "文件超过导出大小限制");
    let mut bytes = Vec::new();
    file.take(limit + 1).read_to_end(&mut bytes)?;
    anyhow::ensure!(bytes.len() as u64 <= limit, "文件超过导出大小限制");
    Ok(bytes)
}
