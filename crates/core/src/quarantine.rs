//! Moves leftovers aside so that a whole cleaning session can be undone.
use crate::model::TargetKind;
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct RegTree {
    pub values: Vec<RegValue>,
    pub children: Vec<(String, RegTree)>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RegValue {
    pub name: String,
    /// Raw Windows type number, so that unusual types survive a round trip.
    pub kind: u32,
    pub data: Vec<u8>,
}

/// Registry access, supplied by the platform layer.
pub trait Registry {
    fn read_tree(&self, path: &str) -> Result<RegTree>;
    fn delete_tree(&self, path: &str) -> Result<()>;
    /// Must fail if the key already exists.
    fn write_tree(&self, path: &str, tree: &RegTree) -> Result<()>;
    fn exists(&self, path: &str) -> Result<bool>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    /// Written before acting; after a crash the item may or may not have moved.
    Planned,
    Quarantined,
    Failed,
    Restored,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Item {
    pub kind: TargetKind,
    pub path: String,
    pub registry: Option<RegTree>,
    pub state: State,
    pub error: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Session {
    pub id: String,
    pub app: String,
    pub items: Vec<Item>,
}

pub struct Quarantine {
    root: PathBuf,
}

impl Quarantine {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    fn dir(&self, id: &str) -> Result<PathBuf> {
        if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
            bail!("invalid session id");
        }
        Ok(self.root.join(id))
    }

    /// Written to a temporary file first, so a crash cannot leave a half-written manifest.
    fn save(&self, s: &Session) -> Result<()> {
        let dir = self.dir(&s.id)?;
        let tmp = dir.join("manifest.tmp");
        let file = fs::File::create(&tmp)?;
        serde_json::to_writer(&file, s)?;
        file.sync_all()?;
        drop(file);
        fs::rename(tmp, dir.join("manifest.json")).context("cannot save the manifest")
    }

    pub fn load(&self, id: &str) -> Result<Session> {
        let path = self.dir(id)?.join("manifest.json");
        let raw = fs::read(&path).with_context(|| format!("no cleaning session \"{id}\""))?;
        Ok(serde_json::from_slice(&raw)?)
    }

    pub fn list(&self) -> Result<Vec<Session>> {
        let Ok(dir) = fs::read_dir(&self.root) else {
            return Ok(vec![]);
        };
        let mut ids: Vec<_> = dir
            .flatten()
            .filter_map(|e| e.file_name().into_string().ok())
            .collect();
        ids.sort();
        Ok(ids.iter().filter_map(|id| self.load(id).ok()).collect())
    }

    /// Registry contents are saved in the manifest before the first change is made.
    pub fn store(
        &self,
        id: &str,
        app: &str,
        targets: &[(TargetKind, String)],
        reg: &dyn Registry,
    ) -> Result<Session> {
        let mut items = Vec::new();
        for (kind, path) in targets {
            let registry = match kind {
                TargetKind::RegistryKey => Some(
                    reg.read_tree(path)
                        .with_context(|| format!("cannot back up {path}"))?,
                ),
                TargetKind::Directory => None,
            };
            let (path, state) = (path.clone(), State::Planned);
            items.push(Item {
                kind: *kind,
                path,
                registry,
                state,
                error: None,
            });
        }
        let mut s = Session {
            id: id.into(),
            app: app.into(),
            items,
        };
        let dir = self.dir(id)?;
        fs::create_dir_all(&self.root)?;
        fs::create_dir(&dir).context("cannot create the quarantine session")?;
        self.save(&s)?;

        for i in 0..s.items.len() {
            let item = &mut s.items[i];
            let done = match item.kind {
                TargetKind::Directory => move_dir(Path::new(&item.path), &dir.join(i.to_string())),
                TargetKind::RegistryKey => reg.delete_tree(&item.path),
            };
            match done {
                Ok(()) => item.state = State::Quarantined,
                Err(e) => {
                    item.state = State::Failed;
                    item.error = Some(format!("{e:#}"));
                }
            }
            self.save(&s)?;
        }
        Ok(s)
    }

    /// Never overwrites. Items that fail stay in quarantine, so it can be run again.
    pub fn restore(&self, id: &str, reg: &dyn Registry) -> Result<Session> {
        let mut s = self.load(id)?;
        let dir = self.dir(id)?;
        for i in 0..s.items.len() {
            let item = &mut s.items[i];
            if item.state == State::Restored {
                continue;
            }
            let stored = dir.join(i.to_string());
            let result = match (&item.kind, &item.registry) {
                (TargetKind::Directory, _) if !stored.exists() => {
                    // Never moved (failed, or crashed before the move): nothing to undo.
                    if Path::new(&item.path).exists() {
                        Ok(())
                    } else {
                        Err(anyhow::anyhow!("missing from quarantine"))
                    }
                }
                (TargetKind::Directory, _) => {
                    let to = Path::new(&item.path);
                    to.parent()
                        .map_or(Ok(()), fs::create_dir_all)
                        .map_err(Into::into)
                        .and_then(|_| move_dir(&stored, to))
                }
                (TargetKind::RegistryKey, Some(tree)) => restore_key(reg, &item.path, tree),
                (TargetKind::RegistryKey, None) => Err(anyhow::anyhow!("no backup in manifest")),
            };
            match result {
                Ok(()) => {
                    item.state = State::Restored;
                    item.error = None;
                }
                Err(e) => item.error = Some(format!("{e:#}")),
            }
            self.save(&s)?;
        }
        Ok(s)
    }
}

fn restore_key(reg: &dyn Registry, path: &str, tree: &RegTree) -> Result<()> {
    if !reg.exists(path)? {
        return reg.write_tree(path, tree);
    }
    if &reg.read_tree(path)? == tree {
        return Ok(());
    }
    bail!("the key exists again with different content; not overwritten")
}

fn move_dir(from: &Path, to: &Path) -> Result<()> {
    let meta =
        fs::symlink_metadata(from).with_context(|| format!("cannot read {}", from.display()))?;
    if !meta.is_dir() || meta.file_type().is_symlink() {
        bail!("not a regular folder");
    }
    if fs::symlink_metadata(to).is_ok() {
        bail!("{} already exists; not overwritten", to.display());
    }
    fs::rename(from, to).context("cannot move (in use, no permission, or on another drive)")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::HashMap;

    #[derive(Default)]
    struct FakeReg(RefCell<HashMap<String, RegTree>>);
    impl Registry for FakeReg {
        fn read_tree(&self, p: &str) -> Result<RegTree> {
            self.0.borrow().get(p).cloned().context("no key")
        }
        fn delete_tree(&self, p: &str) -> Result<()> {
            self.0.borrow_mut().remove(p).map(|_| ()).context("no key")
        }
        fn write_tree(&self, p: &str, t: &RegTree) -> Result<()> {
            self.0.borrow_mut().insert(p.into(), t.clone());
            Ok(())
        }
        fn exists(&self, p: &str) -> Result<bool> {
            Ok(self.0.borrow().contains_key(p))
        }
    }

    fn setup() -> (tempfile::TempDir, Quarantine, String, FakeReg) {
        let t = tempfile::tempdir().unwrap();
        let app = t.path().join("Foo");
        fs::create_dir(&app).unwrap();
        fs::write(app.join("a.txt"), "hello").unwrap();
        let reg = FakeReg::default();
        let value = RegValue {
            name: "v".into(),
            kind: 1,
            data: vec![1, 2],
        };
        reg.write_tree(
            "K",
            &RegTree {
                values: vec![value],
                children: vec![],
            },
        )
        .unwrap();
        let q = Quarantine::new(t.path().join("q"));
        (t, q, app.to_str().unwrap().into(), reg)
    }
    fn targets(p: &str) -> Vec<(TargetKind, String)> {
        vec![
            (TargetKind::Directory, p.into()),
            (TargetKind::RegistryKey, "K".into()),
        ]
    }

    #[test]
    fn round_trip() {
        let (_t, q, p, reg) = setup();
        let before = reg.read_tree("K").unwrap();
        let s = q.store("1", "Foo", &targets(&p), &reg).unwrap();
        assert!(s.items.iter().all(|i| i.state == State::Quarantined));
        assert!(!Path::new(&p).exists() && !reg.exists("K").unwrap());
        let s = q.restore("1", &reg).unwrap();
        assert!(s.items.iter().all(|i| i.state == State::Restored));
        assert_eq!(
            fs::read_to_string(Path::new(&p).join("a.txt")).unwrap(),
            "hello"
        );
        assert_eq!(reg.read_tree("K").unwrap(), before);
    }

    #[test]
    fn restore_never_overwrites_and_can_be_retried() {
        let (_t, q, p, reg) = setup();
        q.store("1", "Foo", &targets(&p), &reg).unwrap();
        fs::create_dir(&p).unwrap();
        reg.write_tree("K", &RegTree::default()).unwrap();
        let s = q.restore("1", &reg).unwrap();
        assert!(s
            .items
            .iter()
            .all(|i| i.state == State::Quarantined && i.error.is_some()));
        fs::remove_dir(&p).unwrap();
        reg.delete_tree("K").unwrap();
        let s = q.restore("1", &reg).unwrap();
        assert!(s.items.iter().all(|i| i.state == State::Restored));
    }

    #[test]
    fn unreadable_registry_changes_nothing() {
        let (_t, q, p, reg) = setup();
        let mut t = targets(&p);
        t.push((TargetKind::RegistryKey, "missing".into()));
        assert!(q.store("1", "Foo", &t, &reg).is_err());
        assert!(Path::new(&p).exists() && reg.exists("K").unwrap());
    }

    #[test]
    fn rejects_path_like_session_ids() {
        let (_t, q, ..) = setup();
        assert!(q.load("..").is_err() && q.load(r"a\b").is_err() && q.load("").is_err());
    }

    #[cfg(unix)]
    #[test]
    fn links_are_not_moved() {
        let (t, q, p, reg) = setup();
        let link = t.path().join("link");
        std::os::unix::fs::symlink(&p, &link).unwrap();
        let target = [(TargetKind::Directory, link.to_str().unwrap().to_string())];
        assert_eq!(
            q.store("1", "x", &target, &reg).unwrap().items[0].state,
            State::Failed
        );
        assert!(link.exists());
    }
}
