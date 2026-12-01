//! File names and relative paths: a title as a file name, and a link in one
//! folder written from another.

/// Characters no file name may hold on macOS or Windows, and what stands in for them.
const ILLEGAL: [(char, char); 9] = [('/', '／'), ('\\', '＼'), (':', '：'), ('*', '＊'), ('?', '？'), ('"', '＂'), ('<', '＜'), ('>', '＞'), ('|', '｜')];
/// Longest name kept, in bytes, before the ` (2)` suffix and the extension.
const NAME_BYTES: usize = 120;

/// A title as a file or folder name (no extension): illegal characters become
/// their full-width forms, control characters spaces; no leading `.`, no
/// trailing dot or space (Windows drops them), Windows device names get a
/// `_`, and at most 120 bytes. Empty: `model::untitled()`.
pub fn file_name_for(title: &str) -> String {
    let mut s: String = title.chars().map(|c| match ILLEGAL.iter().find(|(a, _)| *a == c) {
        Some((_, b)) => *b,
        None if c.is_control() => ' ',
        None => c,
    }).collect();
    s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    let s = s.trim_start_matches(['.', ' ']).trim_end_matches(['.', ' ']);
    let mut s = if s.is_empty() { crate::model::untitled().to_string() } else { s.to_string() };
    if s.len() > NAME_BYTES {
        let mut end = NAME_BYTES;
        while !s.is_char_boundary(end) { end -= 1; }
        s.truncate(end);
        s = s.trim_end_matches(['.', ' ']).to_string();
    }
    let stem = s.split('.').next().unwrap_or("").to_ascii_uppercase();
    let reserved = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")) && stem.as_bytes()[3].is_ascii_digit() && stem.as_bytes()[3] != b'0');
    if reserved { s.insert(stem.len(), '_'); }
    s
}

/// `to` (relative to the document's folder) as written in a file in folder `from`.
pub fn relative(from: &str, to: &str) -> String {
    let a: Vec<&str> = from.split('/').filter(|s| !s.is_empty()).collect();
    let b: Vec<&str> = to.split('/').filter(|s| !s.is_empty()).collect();
    let common = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let mut parts: Vec<&str> = std::iter::repeat_n("..", a.len() - common).collect();
    parts.extend(&b[common..]);
    parts.join("/")
}

/// A link written in a file in folder `from`, relative to the document's folder;
/// `None` when it is not a relative path or leaves that folder.
pub fn resolve(from: &str, href: &str) -> Option<String> {
    if href.is_empty() || href.starts_with('/') || href.starts_with('\\') || href.contains("://") || href.starts_with('#') { return None; }
    let href = href.split(['#', '?']).next().unwrap_or("");
    let mut parts: Vec<&str> = from.split('/').filter(|s| !s.is_empty()).collect();
    for p in href.split(['/', '\\']) {
        match p {
            "" | "." => {}
            ".." => { parts.pop()?; }
            p => parts.push(p),
        }
    }
    (!parts.is_empty()).then(|| parts.join("/"))
}

/// A plain link to a file beside the document (`[报告](附件/报告.pdf)`,
/// `[周报](../工作/周报.md)`): not a place on the page, a web address or a `[[wiki]]` link.
pub fn file_link(url: &str) -> bool {
    !url.starts_with(['#', '?']) && !url.get(..4).is_some_and(|p| p.eq_ignore_ascii_case("www.")) && crate::paste::relative_link(url)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles_become_file_names() {
        assert_eq!(file_name_for("周报"), "周报");
        assert_eq!(file_name_for("a/b\\c:d*e?f\"g<h>i|j"), "a／b＼c：d＊e？f＂g＜h＞i｜j");
        assert_eq!(file_name_for("  ..隐藏. "), "隐藏");
        assert_eq!(file_name_for(""), crate::model::UNTITLED);
        assert_eq!(file_name_for("..."), crate::model::UNTITLED);
        assert_eq!(file_name_for("一\n二\t三"), "一 二 三");
        assert_eq!(file_name_for("con"), "con_");
        assert_eq!(file_name_for("COM3.txt"), "COM3_.txt");
        assert_eq!(file_name_for("COM0"), "COM0");
        assert_eq!(file_name_for("console"), "console");
        let long = file_name_for(&"字".repeat(100));
        assert!(long.len() <= 120 && long.chars().all(|c| c == '字'));
    }

    #[test]
    fn relative_paths() {
        assert_eq!(relative("", "a.xml"), "a.xml");
        assert_eq!(relative("工作", "工作/周报.xml"), "周报.xml");
        assert_eq!(relative("工作/子", "随手记.md"), "../../随手记.md");
        assert_eq!(relative("工作/子", "工作/其他/b.xml"), "../其他/b.xml");
        for (from, to) in [("", "a/b.xml"), ("a/b", "a/c/d.xml"), ("x", "y.md")] {
            assert_eq!(resolve(from, &relative(from, to)).as_deref(), Some(to));
        }
        assert_eq!(resolve("", "../a.xml"), None);
        assert_eq!(resolve("a", "https://x/y"), None);
        assert_eq!(resolve("a", "./b/../c.xml#x"), Some("a/c.xml".into()));
    }
}
