use crate::folders::program_roots;
use crate::registry;
use std::fs;
use std::path::Path;
use std::time::UNIX_EPOCH;
use winreg::RegKey;
use zalix_core::model::{App, Candidate, TargetKind};
use zalix_core::normalize::{is_within, path_key};
use zalix_core::snapshot::Snapshot;

const SOFTWARE: &[&str] = &[r"HKLM64\Software", r"HKLM32\Software", r"HKCU\Software"];

/// Real folders only. Links and junctions are skipped: their target lives elsewhere.
fn subdirs(path: &str) -> Vec<(String, String)> {
    let Ok(dir) = fs::read_dir(path) else {
        return vec![];
    };
    dir.flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir() && !t.is_symlink()))
        .filter_map(|e| {
            Some((
                e.path().to_str()?.to_string(),
                e.file_name().into_string().ok()?,
            ))
        })
        .collect()
}

fn subkeys(path: &str) -> Vec<(String, String)> {
    let Ok(key) = registry::open(path) else {
        return vec![];
    };
    registry::keys(&key)
        .unwrap_or_default()
        .into_iter()
        .map(|n| (format!(r"{path}\{n}"), n))
        .collect()
}

/// `root\X` and `root\Publisher\X`, for folders and registry keys.
pub fn candidates(app: &App) -> Vec<Candidate> {
    let mut out: Vec<Candidate> = Vec::new();
    let roots = program_roots();
    let dirs = roots.iter().map(|r| (TargetKind::Directory, r.as_str()));
    let keys = SOFTWARE.iter().map(|r| (TargetKind::RegistryKey, *r));
    for (kind, root) in dirs.chain(keys) {
        let list = if kind == TargetKind::Directory {
            subdirs
        } else {
            subkeys
        };
        for (path, name) in list(root) {
            // Another root (LocalAppData\Programs) is not a publisher.
            if !roots.iter().any(|r| path_key(r) == path_key(&path)) {
                for (path, child) in list(&path) {
                    out.push(Candidate {
                        kind,
                        path,
                        name: child,
                        publisher_dir: Some(name.clone()),
                    });
                }
            }
            out.push(Candidate {
                kind,
                path,
                name,
                publisher_dir: None,
            });
        }
    }
    if let Some(loc) = app
        .install_location
        .as_deref()
        .map(|l| l.trim_end_matches(['\\', '/']))
    {
        let real = fs::symlink_metadata(loc).is_ok_and(|m| m.is_dir() && !m.is_symlink());
        if real && !out.iter().any(|c| path_key(&c.path) == path_key(loc)) {
            if let Some(name) = Path::new(loc).file_name().and_then(|n| n.to_str()) {
                out.push(Candidate {
                    kind: TargetKind::Directory,
                    path: loc.into(),
                    name: name.into(),
                    publisher_dir: None,
                });
            }
        }
    }
    out
}

/// Program folders plus the registry areas installers write to.
pub fn snapshot(ignore: &[String]) -> Snapshot {
    let mut s = Snapshot::default();
    let roots = program_roots();
    for r in &roots {
        let nested = roots
            .iter()
            .any(|o| path_key(o) != path_key(r) && is_within(r, o));
        if !nested && Path::new(r).is_dir() {
            walk_dir(Path::new(r), ignore, &mut s);
        }
    }
    // HKLM64\Software already contains the 32-bit view.
    for path in [
        r"HKLM64\Software",
        r"HKCU\Software",
        r"HKLM64\System\CurrentControlSet\Services",
    ] {
        match registry::open(path) {
            Ok(key) => walk_key(path, &key, &mut s),
            Err(_) => s.unreadable.push(path.into()),
        }
    }
    s
}

fn walk_dir(dir: &Path, ignore: &[String], s: &mut Snapshot) {
    let Ok(list) = fs::read_dir(dir) else {
        s.unreadable.push(dir.display().to_string());
        return;
    };
    for e in list {
        let Ok(e) = e else {
            s.unreadable.push(dir.display().to_string());
            continue;
        };
        let path = e.path();
        let shown = path.display().to_string();
        if ignore.iter().any(|i| is_within(&shown, i)) {
            continue;
        }
        let Ok(m) = e.metadata() else {
            s.unreadable.push(shown);
            continue;
        };
        let is_dir = m.is_dir() && !m.is_symlink();
        let time = m
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok());
        let print = if is_dir {
            String::new()
        } else {
            format!("{}:{}", m.len(), time.map_or(0, |t| t.as_millis()))
        };
        s.entries.insert(shown, print);
        if is_dir {
            walk_dir(&path, ignore, s);
        }
    }
}

fn walk_key(path: &str, key: &RegKey, s: &mut Snapshot) {
    // FNV-1a: stable between runs, and only used to notice changes.
    let mut hash = 0xcbf29ce484222325u64;
    let mut feed = |bytes: &[u8]| {
        for b in bytes.iter().chain(&[0xff]) {
            hash = (hash ^ u64::from(*b)).wrapping_mul(0x100000001b3);
        }
    };
    let (values, keys) = (registry::values(key), registry::keys(key));
    if values.is_err() || keys.is_err() {
        s.unreadable.push(path.into());
    }
    for (name, v) in values.unwrap_or_default() {
        feed(name.as_bytes());
        feed(&(v.vtype as u32).to_le_bytes());
        feed(&v.bytes);
    }
    s.entries.insert(path.into(), format!("{hash:x}"));
    for name in keys.unwrap_or_default() {
        let child = format!(r"{path}\{name}");
        match registry::open_child(key, &name) {
            Ok(Some(k)) => walk_key(&child, &k, s),
            Ok(None) => {
                s.entries.insert(child, "link".into());
            }
            Err(_) => s.unreadable.push(child),
        }
    }
}
