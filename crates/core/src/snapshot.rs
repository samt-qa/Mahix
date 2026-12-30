//! Before/after pictures of the system, to learn exactly what an installer added.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Snapshot {
    /// Path -> fingerprint (size and modification time for files, empty for folders and keys).
    pub entries: BTreeMap<String, String>,
    /// Places that could not be read; the comparison is blind there.
    pub unreadable: Vec<String>,
}

#[derive(Debug, Default, PartialEq, Serialize)]
pub struct Diff {
    /// Topmost new items only: a new folder stands for everything in it.
    pub added: Vec<String>,
    pub changed: Vec<String>,
    pub removed: Vec<String>,
}

pub fn diff(before: &Snapshot, after: &Snapshot) -> Diff {
    let changed = after
        .entries
        .iter()
        .filter(|(p, f)| before.entries.get(*p).is_some_and(|old| old != *f))
        .map(|(p, _)| p.clone())
        .collect();
    Diff {
        added: topmost(after, before),
        changed,
        removed: topmost(before, after),
    }
}

/// Entries of `a` missing from `b`, without those whose parent is missing too.
fn topmost(a: &Snapshot, b: &Snapshot) -> Vec<String> {
    let missing = |p: &str| a.entries.contains_key(p) && !b.entries.contains_key(p);
    a.entries
        .keys()
        .filter(|p| {
            missing(p)
                && !p
                    .rsplit_once('\\')
                    .is_some_and(|(parent, _)| missing(parent))
        })
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snap(items: &[(&str, &str)]) -> Snapshot {
        Snapshot {
            entries: items
                .iter()
                .map(|(a, b)| (a.to_string(), b.to_string()))
                .collect(),
            ..Default::default()
        }
    }

    #[test]
    fn reports_topmost_changes() {
        let before = snap(&[(r"C:\A", ""), (r"C:\A\x", "1"), (r"C:\Old", "")]);
        let after = snap(&[
            (r"C:\A", ""),
            (r"C:\A\x", "2"),
            (r"C:\New", ""),
            (r"C:\New\f", "1"),
            (r"C:\New b", ""),
        ]);
        let d = diff(&before, &after);
        assert_eq!(d.added, [r"C:\New", r"C:\New b"]);
        assert_eq!(d.changed, [r"C:\A\x"]);
        assert_eq!(d.removed, [r"C:\Old"]);
    }
}
