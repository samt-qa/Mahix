use anyhow::{bail, Context, Result};
use mahix_core::quarantine::{RegTree, RegValue, Registry};
use std::io::ErrorKind;
use winreg::enums::*;
use winreg::{RegKey, HKEY};

/// Deep enough for any real program; stops runaway recursion.
const MAX_DEPTH: usize = 64;

/// `HKLM64\..`, `HKLM32\..` and `HKCU\..` are this project's notation for the two views.
fn resolve(path: &str) -> Result<(HKEY, String)> {
    let (hive, sub) = path.split_once('\\').context("incomplete registry path")?;
    Ok(match hive {
        "HKCU" => (HKEY_CURRENT_USER, sub.into()),
        "HKLM64" => (HKEY_LOCAL_MACHINE, sub.into()),
        "HKLM32" => {
            let (software, rest) = sub.split_at_checked(8).unwrap_or((sub, ""));
            if !software.eq_ignore_ascii_case("software")
                || !(rest.is_empty() || rest.starts_with('\\'))
            {
                bail!("the 32-bit view only covers Software");
            }
            (HKEY_LOCAL_MACHINE, format!(r"Software\WOW6432Node{rest}"))
        }
        _ => bail!("unknown registry hive {hive}"),
    })
}

pub fn open(path: &str) -> Result<RegKey> {
    let (hive, sub) = resolve(path)?;
    Ok(RegKey::predef(hive).open_subkey(sub)?)
}

/// Opens a direct child, or `None` when it is a symbolic link to another key.
/// Following links would back up, delete or walk keys that belong to someone else.
pub fn open_child(key: &RegKey, name: &str) -> std::io::Result<Option<RegKey>> {
    let child = key.open_subkey_with_options_flags(name, REG_OPTION_OPEN_LINK, KEY_READ)?;
    let link = child
        .get_raw_value("SymbolicLinkValue")
        .is_ok_and(|v| v.vtype == REG_LINK);
    Ok((!link).then_some(child))
}

type Values = Vec<(String, winreg::RegValue<'static>)>;

/// winreg's iterators can return the same error forever (seen on `Perflib\009`),
/// so they must always stop at the first one.
pub fn values(key: &RegKey) -> std::io::Result<Values> {
    key.enum_values().collect()
}

pub fn keys(key: &RegKey) -> std::io::Result<Vec<String>> {
    key.enum_keys().collect()
}

fn read(key: &RegKey, depth: usize) -> Result<RegTree> {
    if depth > MAX_DEPTH {
        bail!("registry key is nested too deeply");
    }
    let mut tree = RegTree::default();
    for (name, v) in values(key)? {
        tree.values.push(RegValue {
            name,
            kind: v.vtype as u32,
            data: v.bytes.to_vec(),
        });
    }
    for name in keys(key)? {
        let sub = open_child(key, &name)?.context("the key contains a registry link")?;
        let child = read(&sub, depth + 1)?;
        tree.children.push((name, child));
    }
    Ok(tree)
}

fn reg_type(kind: u32) -> Result<RegType> {
    Ok(match kind {
        0 => REG_NONE,
        1 => REG_SZ,
        2 => REG_EXPAND_SZ,
        3 => REG_BINARY,
        4 => REG_DWORD,
        5 => REG_DWORD_BIG_ENDIAN,
        6 => REG_LINK,
        7 => REG_MULTI_SZ,
        8 => REG_RESOURCE_LIST,
        9 => REG_FULL_RESOURCE_DESCRIPTOR,
        10 => REG_RESOURCE_REQUIREMENTS_LIST,
        11 => REG_QWORD,
        _ => bail!("unknown registry value type {kind}"),
    })
}

fn write(key: &RegKey, tree: &RegTree) -> Result<()> {
    for v in &tree.values {
        let value = winreg::RegValue {
            bytes: v.data.as_slice().into(),
            vtype: reg_type(v.kind)?,
        };
        key.set_raw_value(&v.name, &value)?;
    }
    for (name, child) in &tree.children {
        write(&key.create_subkey(name)?.0, child)?;
    }
    Ok(())
}

pub struct WinRegistry;

impl Registry for WinRegistry {
    fn read_tree(&self, path: &str) -> Result<RegTree> {
        let (hive, sub) = resolve(path)?;
        let key = open_child(&RegKey::predef(hive), &sub)?.context("the key is a registry link")?;
        read(&key, 0)
    }

    fn delete_tree(&self, path: &str) -> Result<()> {
        let (hive, sub) = resolve(path)?;
        RegKey::predef(hive)
            .delete_subkey_all(sub)
            .context("cannot delete the registry key")
    }

    fn write_tree(&self, path: &str, tree: &RegTree) -> Result<()> {
        let (hive, sub) = resolve(path)?;
        let (key, how) = RegKey::predef(hive).create_subkey(sub)?;
        if how != REG_CREATED_NEW_KEY {
            bail!("the registry key already exists");
        }
        // Do not leave half a key behind: it would block the next attempt.
        write(&key, tree).inspect_err(|_| {
            let _ = self.delete_tree(path);
        })
    }

    fn exists(&self, path: &str) -> Result<bool> {
        let (hive, sub) = resolve(path)?;
        match RegKey::predef(hive).open_subkey(sub) {
            Ok(_) => Ok(true),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(false),
            Err(e) => Err(e.into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_both_views() {
        let sub = |p| resolve(p).map(|r| r.1).ok();
        assert_eq!(sub(r"HKLM32\Software").unwrap(), r"Software\WOW6432Node");
        assert_eq!(
            sub(r"HKLM32\Software\Foo").unwrap(),
            r"Software\WOW6432Node\Foo"
        );
        assert_eq!(sub(r"HKLM64\Software\Foo").unwrap(), r"Software\Foo");
        assert_eq!(sub(r"HKLM32\System\Foo"), None);
        assert_eq!(sub(r"HKLM32\Softwares"), None);
        assert_eq!(sub("HKCU"), None);
    }
}
