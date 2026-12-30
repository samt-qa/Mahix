use crate::folders::expand;
use crate::registry::{self, WinRegistry};
use anyhow::{Context, Result};
use mahix_core::model::App;
use mahix_core::quarantine::Registry;
use winreg::RegKey;

const UNINSTALL: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";
const SOURCES: &[(&str, &str)] = &[("hklm64", "HKLM64"), ("hklm32", "HKLM32"), ("hkcu", "HKCU")];

/// Every registered program, including hidden system components.
/// Callers need those too: a hidden component can still own a shared folder.
pub fn all() -> Result<Vec<(App, bool)>> {
    let mut apps = Vec::new();
    for (source, hive) in SOURCES {
        let path = format!(r"{hive}\{UNINSTALL}");
        if !WinRegistry.exists(&path)? {
            continue;
        }
        let root = registry::open(&path)?;
        for name in registry::keys(&root)? {
            let key = root
                .open_subkey(&name)
                .with_context(|| format!("cannot read {path}\\{name}"))?;
            if let Some(app) = read(source, &name, &key) {
                apps.push(app);
            }
        }
    }
    apps.sort_by_key(|(a, _)| a.name.to_lowercase());
    Ok(apps)
}

fn read(source: &str, key_name: &str, key: &RegKey) -> Option<(App, bool)> {
    let text = |n: &str| {
        let v = key.get_value::<String, _>(n).ok()?;
        let v = v.trim_matches(|c: char| c == '\0' || c.is_whitespace());
        (!v.is_empty()).then(|| v.to_string())
    };
    let flag = |n: &str| key.get_value::<u32, _>(n).is_ok_and(|v| v != 0);
    let app = App {
        id: format!("{source}:{key_name}"),
        name: text("DisplayName")?,
        publisher: text("Publisher"),
        version: text("DisplayVersion"),
        install_location: text("InstallLocation").map(|l| expand(l.trim_matches('"'))),
        uninstall_command: text("UninstallString").map(|c| expand(&c)),
        quiet_uninstall_command: text("QuietUninstallString").map(|c| expand(&c)),
        size_kb: key.get_value::<u32, _>("EstimatedSize").ok().map(u64::from),
        is_msi: flag("WindowsInstaller"),
    };
    let hidden = flag("SystemComponent") || text("ParentKeyName").is_some();
    Some((app, hidden))
}

pub fn is_registered(id: &str) -> Result<bool> {
    let (source, name) = id.split_once(':').context("invalid app id")?;
    let hive = SOURCES
        .iter()
        .find(|(s, _)| *s == source)
        .context("unknown app source")?
        .1;
    WinRegistry.exists(&format!(r"{hive}\{UNINSTALL}\{name}"))
}
