use anyhow::{bail, Context, Result};
use clap::{Parser, Subcommand};
use std::fs;
use std::io::{BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use zalix_core::model::{App, Confidence, Leftover, TargetKind};
use zalix_core::normalize::is_within;
use zalix_core::quarantine::{Quarantine, Session, State};
use zalix_core::score::score;
use zalix_core::snapshot::{diff, Snapshot};
use zalix_windows::{apps, folders, registry::WinRegistry, run as runner, scan};

#[derive(Parser)]
#[command(
    name = "zalix",
    version,
    about = "Uninstall programs, find what they left behind, undo any cleanup"
)]
struct Cli {
    /// Machine-readable output
    #[arg(long, global = true)]
    json: bool,
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// List installed programs
    List {
        filter: Option<String>,
        /// Include hidden system components
        #[arg(long)]
        all: bool,
    },
    /// Show what belongs to a program, and why
    Leftovers { app: String },
    /// Run the program's own uninstaller
    Uninstall {
        app: String,
        /// No windows, if the program supports it
        #[arg(long)]
        quiet: bool,
        /// Seconds to wait for uninstallers that continue in the background
        #[arg(long, default_value_t = 30)]
        wait: u64,
    },
    /// Move leftovers to quarantine (only previews without --yes)
    Clean {
        app: String,
        #[arg(long)]
        yes: bool,
        #[arg(long)]
        include_medium: bool,
    },
    /// List past cleaning sessions
    History,
    /// Undo a cleaning session
    Restore { session: String },
    /// Save a picture of the system to a file
    Snapshot { file: PathBuf },
    /// Compare two pictures
    Diff { before: PathBuf, after: PathBuf },
}

fn quarantine() -> Result<Quarantine> {
    Ok(Quarantine::new(folders::data_dir()?.join("quarantine")))
}

pub fn run() -> Result<ExitCode> {
    let cli = Cli::parse();
    let json = cli.json;
    match cli.cmd {
        Cmd::List { filter, all } => list(filter, all, json)?,
        Cmd::Leftovers { app } => {
            let t = find(&app)?;
            show_leftovers(&t, &leftovers(&t)?, json)?;
        }
        Cmd::Uninstall { app, quiet, wait } => return uninstall(&app, quiet, wait),
        Cmd::Clean {
            app,
            yes,
            include_medium,
        } => return clean(&app, yes, include_medium, json),
        Cmd::History => {
            let sessions = quarantine()?.list()?;
            if json {
                print_json(&sessions)?;
            } else {
                for s in &sessions {
                    show_session(s);
                }
                if sessions.is_empty() {
                    println!("No cleaning sessions.");
                }
            }
        }
        Cmd::Restore { session } => {
            let s = quarantine()?.restore(&session, &WinRegistry)?;
            show_session(&s);
            return Ok(exit(s.items.iter().all(|i| i.state == State::Restored)));
        }
        Cmd::Snapshot { file } => take_snapshot(&file)?,
        Cmd::Diff { before, after } => {
            let d = diff(&read_snapshot(&before)?, &read_snapshot(&after)?);
            if json {
                print_json(&d)?;
            } else {
                for (sign, items) in [('+', &d.added), ('~', &d.changed), ('-', &d.removed)] {
                    items.iter().for_each(|p| println!("{sign} {p}"));
                }
            }
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn exit(ok: bool) -> ExitCode {
    if ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn print_json(v: &impl serde::Serialize) -> Result<()> {
    println!("{}", serde_json::to_string_pretty(v)?);
    Ok(())
}

fn list(filter: Option<String>, all: bool, json: bool) -> Result<()> {
    let filter = filter.unwrap_or_default().to_lowercase();
    let found: Vec<App> = apps::all()?
        .into_iter()
        .filter(|(a, hidden)| (all || !hidden) && a.name.to_lowercase().contains(&filter))
        .map(|(a, _)| a)
        .collect();
    if json {
        return print_json(&found);
    }
    for a in &found {
        let size = a
            .size_kb
            .map(|k| format!("{:.1} MB", k as f64 / 1024.0))
            .unwrap_or_default();
        println!(
            "{:<44} {:<16} {:>10}  {}",
            a.name,
            a.version.as_deref().unwrap_or(""),
            size,
            a.id
        );
    }
    println!("{} programs", found.len());
    Ok(())
}

struct Target {
    app: App,
    installed: bool,
}

/// Installed programs, plus those removed earlier through Zalix.
fn find(query: &str) -> Result<Target> {
    let mut all: Vec<Target> = apps::all()?
        .into_iter()
        .map(|(app, _)| Target {
            app,
            installed: true,
        })
        .collect();
    for app in records()? {
        if !all.iter().any(|t| t.app.id == app.id) {
            all.push(Target {
                app,
                installed: false,
            });
        }
    }
    let q = query.to_lowercase();
    let tests: [&dyn Fn(&App) -> bool; 3] = [
        &|a| a.id.to_lowercase() == q,
        &|a| a.name.to_lowercase() == q,
        &|a| a.name.to_lowercase().contains(&q),
    ];
    for test in tests {
        let hits: Vec<usize> = (0..all.len()).filter(|&i| test(&all[i].app)).collect();
        match hits[..] {
            [] => continue,
            [i] => return Ok(all.swap_remove(i)),
            _ => {
                let names: Vec<_> = hits
                    .iter()
                    .map(|&i| format!("  {}  [{}]", all[i].app.name, all[i].app.id))
                    .collect();
                bail!(
                    "several programs match; use the id in brackets:\n{}",
                    names.join("\n")
                );
            }
        }
    }
    bail!("no installed or recently removed program matches \"{query}\"")
}

fn records() -> Result<Vec<App>> {
    let Ok(dir) = fs::read_dir(folders::data_dir()?.join("removed")) else {
        return Ok(vec![]);
    };
    Ok(dir
        .flatten()
        .filter_map(|e| serde_json::from_slice(&fs::read(e.path()).ok()?).ok())
        .collect())
}

/// The registry entry disappears with the app, so it is remembered for the leftover scan.
fn remember(app: &App) -> Result<()> {
    let dir = folders::data_dir()?.join("removed");
    fs::create_dir_all(&dir)?;
    let name: String = app.id.bytes().map(|b| format!("{b:02x}")).collect();
    let name = &name[name.len().saturating_sub(180)..];
    fs::write(
        dir.join(format!("{name}.json")),
        serde_json::to_vec_pretty(app)?,
    )?;
    Ok(())
}

fn leftovers(t: &Target) -> Result<Vec<Leftover>> {
    let others: Vec<App> = apps::all()?
        .into_iter()
        .map(|(a, _)| a)
        .filter(|a| a.id != t.app.id)
        .collect();
    let protected = folders::protected()?;
    let found: Vec<Leftover> = scan::candidates(&t.app)
        .iter()
        .filter_map(|c| score(&t.app, &others, c, &protected))
        .collect();
    // An item inside another one that is at least as certain goes along with it.
    let covered = |l: &Leftover| {
        found.iter().any(|o| {
            o.candidate.path != l.candidate.path
                && o.confidence >= l.confidence
                && o.confidence != Confidence::Blocked
                && is_within(&l.candidate.path, &o.candidate.path)
        })
    };
    let mut out: Vec<Leftover> = found.iter().filter(|l| !covered(l)).cloned().collect();
    out.sort_by(|a, b| {
        b.confidence
            .cmp(&a.confidence)
            .then_with(|| a.candidate.path.cmp(&b.candidate.path))
    });
    Ok(out)
}

fn show_leftovers(t: &Target, found: &[Leftover], json: bool) -> Result<()> {
    if json {
        return print_json(&found);
    }
    println!("{} [{}]", t.app.name, t.app.id);
    if t.installed {
        println!("Still installed: these items are in use, not leftovers.");
    }
    for l in found {
        println!(
            "\n{:<8} {}",
            format!("{:?}", l.confidence).to_uppercase(),
            l.candidate.path
        );
        for r in &l.reasons {
            println!("         {:>+4}  {}", r.weight, r.text);
        }
    }
    if found.is_empty() {
        println!("Nothing found.");
    }
    Ok(())
}

fn uninstall(query: &str, quiet: bool, wait: u64) -> Result<ExitCode> {
    let t = find(query)?;
    if !t.installed {
        bail!(
            "\"{}\" is already removed; see: zalix leftovers \"{}\"",
            t.app.name,
            t.app.id
        );
    }
    remember(&t.app)?;
    println!("Running the uninstaller of {}...", t.app.name);
    let gone = runner::uninstall(&t.app, quiet, Duration::from_secs(wait))?;
    if gone {
        println!(
            "Removed. Check what is left with: zalix leftovers \"{}\"",
            t.app.id
        );
    } else {
        println!("Still registered: the uninstaller was cancelled, failed, or is still running.");
    }
    Ok(exit(gone))
}

fn clean(query: &str, yes: bool, include_medium: bool, json: bool) -> Result<ExitCode> {
    let t = find(query)?;
    if t.installed {
        bail!("\"{}\" is still installed; uninstall it first", t.app.name);
    }
    let least = if include_medium {
        Confidence::Medium
    } else {
        Confidence::High
    };
    let mut found = leftovers(&t)?;
    found.retain(|l| l.confidence >= least);
    if !yes || found.is_empty() {
        show_leftovers(&t, &found, json)?;
        if !json && !found.is_empty() {
            println!("\nPreview only, nothing was changed. Add --yes to move these to quarantine.");
        }
        return Ok(ExitCode::SUCCESS);
    }
    let targets: Vec<(TargetKind, String)> = found
        .into_iter()
        .map(|l| (l.candidate.kind, l.candidate.path))
        .collect();
    let id = SystemTime::now()
        .duration_since(UNIX_EPOCH)?
        .as_millis()
        .to_string();
    let s = quarantine()?.store(&id, &t.app.name, &targets, &WinRegistry)?;
    if json {
        print_json(&s)?;
    } else {
        show_session(&s);
        println!("Undo with: zalix restore {id}");
    }
    Ok(exit(s.items.iter().all(|i| i.state == State::Quarantined)))
}

fn show_session(s: &Session) {
    println!("{}  {}", s.id, s.app);
    for i in &s.items {
        println!("  {:<12} {}", format!("{:?}", i.state), i.path);
        if let Some(e) = &i.error {
            println!("               {e}");
        }
    }
}

fn take_snapshot(file: &Path) -> Result<()> {
    let out = fs::File::create_new(file)
        .with_context(|| format!("cannot create {} (it must not exist)", file.display()))?;
    let mut ignore = vec![folders::data_dir()?.display().to_string()];
    ignore.push(std::path::absolute(file)?.display().to_string());
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        ignore.push(format!(r"{local}\Temp"));
    }
    let s = scan::snapshot(&ignore);
    let mut w = BufWriter::new(out);
    serde_json::to_writer(&mut w, &s)?;
    w.flush()?;
    println!(
        "{} items saved, {} places could not be read",
        s.entries.len(),
        s.unreadable.len()
    );
    Ok(())
}

fn read_snapshot(file: &Path) -> Result<Snapshot> {
    let f = fs::File::open(file).with_context(|| format!("cannot open {}", file.display()))?;
    serde_json::from_reader(BufReader::new(f)).context("not an Zalix snapshot")
}
