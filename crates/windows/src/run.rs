use crate::apps::is_registered;
use anyhow::{anyhow, bail, Context, Result};
use mahix_core::command::parse;
use mahix_core::model::App;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

const ERROR_ELEVATION_REQUIRED: i32 = 740;

/// Runs the app's own uninstaller. Returns whether the app is no longer registered.
pub fn uninstall(app: &App, quiet: bool, wait: Duration) -> Result<bool> {
    let normal = app.uninstall_command.as_deref();
    let raw = match (quiet, &app.quiet_uninstall_command) {
        (true, Some(q)) => q,
        (true, None) if !app.is_msi => bail!("this app has no quiet uninstall command"),
        _ => normal.context("this app registered no uninstall command")?,
    };
    let mut cmd = parse(raw, |p| Path::new(p).is_file())
        .with_context(|| format!("cannot understand the uninstall command: {raw}"))?;
    if quiet && app.quiet_uninstall_command.is_none() {
        cmd.args.push_str(" /qn /norestart");
    }
    let status = Command::new(&cmd.program).raw_arg(&cmd.args).status().map_err(|e| {
        if e.raw_os_error() == Some(ERROR_ELEVATION_REQUIRED) {
            anyhow!("this uninstaller needs administrator rights: open the terminal as administrator")
        } else {
            anyhow!("cannot start {}: {e}", cmd.program)
        }
    })?;

    // Many uninstallers continue in a copy of themselves after the first process exits.
    let end = Instant::now()
        + if status.success() {
            wait
        } else {
            Duration::ZERO
        };
    loop {
        if !is_registered(&app.id)? {
            return Ok(true);
        }
        if Instant::now() >= end {
            return Ok(false);
        }
        std::thread::sleep(Duration::from_millis(500));
    }
}
