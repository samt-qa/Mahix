//! Turns display names into comparable keys.

const NOISE: &[&str] = &["x64", "x86", "64-bit", "32-bit", "version", "edition"];
const COMPANY: &[&str] = &[
    "inc",
    "llc",
    "ltd",
    "limited",
    "corp",
    "corporation",
    "gmbh",
    "co",
    "sa",
    "srl",
    "bv",
    "ag",
];

fn is_version(token: &str) -> bool {
    let t = token.strip_prefix(['v', 'V']).unwrap_or(token);
    t.starts_with(|c: char| c.is_ascii_digit())
        && t.contains('.')
        && t.chars().all(|c| c.is_ascii_digit() || c == '.')
}

/// `+` and `#` are kept: "Notepad++" must never become Windows' own "Notepad".
fn squash(token: &str) -> String {
    token
        .chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, '+' | '#'))
        .flat_map(char::to_lowercase)
        .collect()
}

fn without_brackets(s: &str) -> String {
    let mut depth = 0usize;
    s.chars()
        .filter(|c| match c {
            '(' | '[' => {
                depth += 1;
                false
            }
            ')' | ']' => {
                depth = depth.saturating_sub(1);
                false
            }
            _ => depth == 0,
        })
        .collect()
}

/// "7-Zip 24.08 (x64 edition)" -> "7zip"
pub fn app_key(name: &str) -> String {
    without_brackets(name)
        .split_whitespace()
        .filter(|t| !is_version(t) && !NOISE.contains(&t.to_lowercase().as_str()))
        .map(squash)
        .collect()
}

/// "Mozilla Corporation" -> "mozilla"
pub fn publisher_key(name: &str) -> String {
    without_brackets(name)
        .split_whitespace()
        .map(squash)
        .filter(|t| !COMPANY.contains(&t.as_str()))
        .collect()
}

/// Lowercase, backslashes only, no trailing separator, no quotes.
pub fn path_key(path: &str) -> String {
    let p = path
        .trim()
        .trim_matches('"')
        .replace('/', "\\")
        .to_lowercase();
    p.trim_end_matches('\\').to_string()
}

/// True when `inner` is `outer` or lies below it.
pub fn is_within(inner: &str, outer: &str) -> bool {
    let (i, o) = (path_key(inner), path_key(outer));
    !o.is_empty() && (i == o || i.strip_prefix(&o).is_some_and(|r| r.starts_with('\\')))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        assert_eq!(app_key("7-Zip 24.08 (x64 edition)"), "7zip");
        assert_eq!(app_key("Python 3.12.1 (64-bit)"), "python");
        assert_eq!(app_key("Office 2021"), "office2021");
        assert_eq!(app_key("مشغل الصوت 2.1"), "مشغلالصوت");
        assert_eq!(publisher_key("Mozilla Corporation"), "mozilla");
        assert_eq!(publisher_key("Foo Bar, Inc."), "foobar");
    }

    #[test]
    fn notepad_plus_plus_is_not_notepad() {
        assert_ne!(app_key("Notepad++"), app_key("Notepad"));
    }

    #[test]
    fn containment_respects_path_boundaries() {
        assert!(is_within(r"C:\Apps\Foo\bin", r"c:\apps\foo\"));
        assert!(!is_within(r"C:\Apps\Foobar", r"C:\Apps\Foo"));
        assert!(!is_within(r"C:\Apps", ""));
    }
}
