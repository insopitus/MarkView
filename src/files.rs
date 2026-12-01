//! The files a Markdown-only build opens where they are.

use std::path::Path;

/// What 打开 offers: Markdown, edited in place.
pub const MARKDOWN_EXTS: [&str; 3] = ["md", "markdown", "mdown"];

pub fn is_markdown_path(p: &Path) -> bool {
    p.extension().and_then(|e| e.to_str()).is_some_and(|e| MARKDOWN_EXTS.contains(&e.to_ascii_lowercase().as_str()))
}

/// A file this build edits where it is: Markdown.
pub fn opens_here(p: &Path) -> bool {
    p.file_name().and_then(|n| n.to_str()).and_then(fdl_core::shown::kind_of_name).is_some_and(|(kind, markdown)| kind.is_doc() && markdown)
}

/// Opening it would run something (an app, a script, an installer): a link
/// in a note someone sent must not, so it only shows in the Finder.
pub fn runs_program(p: &Path) -> bool {
    const RUN: &[&str] = &["app", "command", "tool", "terminal", "sh", "bash", "zsh", "csh", "fish", "py", "pyw", "pl", "rb", "php", "js", "jse",
        "scpt", "applescript", "workflow", "action", "pkg", "mpkg", "dmg", "jar", "exe", "com", "bat", "cmd", "msi", "msix", "ps1", "vbs", "vbe",
        "wsf", "wsh", "scr", "pif", "hta", "cpl", "reg", "lnk", "desktop", "appimage", "run", "url", "webloc", "inetloc", "fileloc"];
    // No extension: it may be a program.
    p.extension().and_then(|e| e.to_str()).is_none_or(|e| RUN.contains(&e.to_ascii_lowercase().as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn markdown_opens_here() {
        assert!(opens_here(&PathBuf::from("notes.md")));
        assert!(opens_here(&PathBuf::from("notes.MARKDOWN")));
        assert!(!opens_here(&PathBuf::from("notes.docx")));
    }

    #[test]
    fn programs_only_show() {
        assert!(runs_program(Path::new("run.sh")));
        assert!(runs_program(Path::new("setup")));
        assert!(!runs_program(Path::new("report.pdf")));
    }
}
