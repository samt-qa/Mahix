//! Locations that are never touched, whatever the score says.
use crate::model::{Candidate, TargetKind};
use crate::normalize::{is_within, path_key};

/// System locations, resolved by the platform layer.
#[derive(Debug, Clone, Default)]
pub struct Protected {
    /// The folder and everything below it: Windows, Documents, Desktop...
    pub trees: Vec<String>,
    /// Only the folder itself and its ancestors: Program Files, AppData...
    pub roots: Vec<String>,
}

/// Folder and key names shared by Windows or by many programs.
const SHARED_NAMES: &[&str] = &[
    "microsoft",
    "windows",
    "common files",
    "package cache",
    "packages",
    "temp",
    "programs",
    "programdata",
    "classes",
    "policies",
    "wow6432node",
    "clients",
    "registeredapplications",
    "odbc",
    "windowsapps",
    "windows nt",
    "windows defender",
    "internet explorer",
    "microsoft.net",
    "installshield installation information",
    "start menu",
    "desktop",
    "documents",
    "virtualstore",
    "appdata",
    "mahix",
    "drivers",
];

impl Protected {
    pub fn blocks(&self, c: &Candidate) -> Option<String> {
        if SHARED_NAMES.contains(&c.name.trim().to_lowercase().as_str()) {
            return Some(format!(
                "\"{}\" is shared by Windows or many programs",
                c.name
            ));
        }
        if c.kind == TargetKind::RegistryKey {
            // HIVE\Software\Name is the shallowest key that can belong to an app.
            return (path_key(&c.path).split('\\').count() < 3)
                .then(|| "registry key is too close to the root".into());
        }
        let p = path_key(&c.path);
        let b = p.as_bytes();
        let drive_path = b.len() > 3 && b[0].is_ascii_alphabetic() && &b[1..3] == b":\\";
        if !drive_path || p.split('\\').any(|s| s == ".." || s == "." || s.is_empty()) {
            return Some("not a plain folder path on a local drive".into());
        }
        if let Some(t) = self.trees.iter().find(|t| is_within(&p, t)) {
            return Some(format!("inside protected folder {t}"));
        }
        self.trees
            .iter()
            .chain(&self.roots)
            .find(|r| is_within(r, &p))
            .map(|r| format!("contains or is protected folder {r}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(path: &str) -> Candidate {
        Candidate {
            kind: TargetKind::Directory,
            path: path.into(),
            name: path
                .trim_end_matches('\\')
                .rsplit('\\')
                .next()
                .unwrap()
                .into(),
            publisher_dir: None,
        }
    }

    #[test]
    fn protects_system_and_personal_folders() {
        let p = Protected {
            trees: vec![r"C:\Windows".into(), r"C:\Users\me\Documents".into()],
            roots: vec![
                r"C:\Program Files".into(),
                r"C:\Users\me\AppData\Local".into(),
            ],
        };
        for bad in [
            r"C:\",
            "C:",
            "",
            r"C:\Windows\Foo",
            r"C:\Program Files",
            r"C:\Program Files\",
            r"C:\Users",
            r"C:\Users\me",
            r"C:\Users\me\Documents\Foo",
            r"\\server\share\Foo",
            r"C:\Program Files\Foo\..\..\Windows",
            r"Foo\Bar",
            r"C:\Program Files\Common Files",
        ] {
            assert!(p.blocks(&dir(bad)).is_some(), "{bad} must be blocked");
        }
        assert_eq!(p.blocks(&dir(r"C:\Program Files\Foo")), None);
        assert_eq!(p.blocks(&dir(r"D:\Games\Foo")), None);
    }

    #[test]
    fn protects_shallow_registry_keys() {
        let key = |path: &str| Candidate {
            kind: TargetKind::RegistryKey,
            ..dir(path)
        };
        let p = Protected::default();
        assert!(p.blocks(&key(r"HKLM64\Software")).is_some());
        assert!(p.blocks(&key(r"HKLM64\Software\Microsoft")).is_some());
        assert!(p.blocks(&key(r"HKCU\Software\Foo")).is_none());
    }
}
