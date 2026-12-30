use crate::registry;
use anyhow::{Context, Result};
use std::env::var;
use std::path::PathBuf;
use zalix_core::normalize::path_key;
use zalix_core::protect::Protected;

/// Folders whose direct children usually belong to programs.
pub fn program_roots() -> Vec<String> {
    let mut roots: Vec<String> = [
        "ProgramFiles",
        "ProgramFiles(x86)",
        "ProgramData",
        "LOCALAPPDATA",
        "APPDATA",
    ]
    .iter()
    .filter_map(|v| var(v).ok())
    .collect();
    if let Ok(local) = var("LOCALAPPDATA") {
        roots.push(format!(r"{local}\Programs"));
    }
    if let Ok(profile) = var("USERPROFILE") {
        roots.push(format!(r"{profile}\AppData\LocalLow"));
    }
    let mut seen = std::collections::HashSet::new();
    roots.retain(|r| !r.trim().is_empty() && seen.insert(path_key(r)));
    roots
}

/// Fails rather than returning an incomplete list.
pub fn protected() -> Result<Protected> {
    let windows = var("SystemRoot").context("SystemRoot is not set")?;
    let profile = var("USERPROFILE").context("USERPROFILE is not set")?;
    let mut trees = vec![windows];
    for name in [
        "Documents",
        "Desktop",
        "Downloads",
        "Pictures",
        "Music",
        "Videos",
        "OneDrive",
    ] {
        trees.push(format!(r"{profile}\{name}"));
    }
    if let Ok(public) = var("PUBLIC") {
        trees.push(public);
    }
    if let Ok(one_drive) = var("OneDrive") {
        trees.push(one_drive);
    }
    // Personal folders can be moved to another place or drive.
    let shell = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\User Shell Folders";
    if let Ok(key) = registry::open(shell) {
        for name in [
            "Personal",
            "Desktop",
            "My Pictures",
            "My Music",
            "My Video",
            "{374DE290-123F-4565-9164-39C4925E467B}", // Downloads
        ] {
            if let Ok(path) = key.get_value::<String, _>(name) {
                trees.push(expand(&path));
            }
        }
    }
    trees.retain(|t| !t.trim().is_empty());
    let mut roots = program_roots();
    roots.push(profile);
    Ok(Protected { trees, roots })
}

/// Replaces `%NAME%`; unknown names are left as they are.
pub fn expand(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some((head, tail)) = rest.split_once('%') {
        out.push_str(head);
        match tail
            .split_once('%')
            .and_then(|(n, after)| Some((var(n).ok()?, after)))
        {
            Some((value, after)) => {
                out.push_str(&value);
                rest = after;
            }
            None => {
                out.push('%');
                rest = tail;
            }
        }
    }
    out + rest
}

pub fn data_dir() -> Result<PathBuf> {
    Ok(PathBuf::from(var("LOCALAPPDATA").context("LOCALAPPDATA is not set")?).join("Zalix"))
}
