<div align="center">

<img src="assets/icon/icon.svg" width="96" height="96" alt="Mahix icon">

# Mahix

**Removes Windows programs, finds what they left behind, says why, and can undo every cleanup.**

[![CI](https://github.com/samt-qa/Mahix/actions/workflows/ci.yml/badge.svg)](https://github.com/samt-qa/Mahix/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-8A1538.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/rust-stable-B8963E.svg)](https://www.rust-lang.org)
[![Platform: Windows](https://img.shields.io/badge/platform-Windows%20x64-informational.svg)](#build)
[![Status: early](https://img.shields.io/badge/status-early%20development-orange.svg)](#status)

**English** · [العربية](README.ar.md)

</div>

> [!WARNING]
> Mahix is at its first stage: a command line tool. Its full cycle is tested on Windows with a made-up
> program at every change, but **not yet with many real ones**. Try it in a virtual machine first.

## What it does

- **Removes programs** with their own uninstallers, quietly where they support it.
- **Finds leftovers** in the program and data folders, and in both views of the registry.
- **Explains every match.** Each item has a confidence level and the reasons for it.
- **Undoes a cleanup.** Files and registry keys go to quarantine together, and come back with one command.
- **Shows what an installer added**, by comparing the system before and after.
- **Stays small.** One file, no runtime to install, and no network code.

```text
> mahix leftovers "Foo Player 2.1"
HIGH     C:\Program Files\Acme\Foo Player
          +70  name matches "Foo Player 2.1"
          +20  inside publisher folder "Acme"

MEDIUM   C:\Stuff
          +50  is the install folder the app registered

LOW      C:\Program Files\Other\Foo Player
          +70  name matches "Foo Player 2.1"
          -40  inside "Other", which is not this app's publisher
```

## Safe by default

- `clean` only previews until you add `--yes`, and refuses programs that are still installed.
- Only high-confidence items are moved, unless you ask for medium ones too.
- Anything another installed program shares is blocked. So are Windows and your personal folders.
- Links and junctions are never followed.
- Restoring never overwrites what is there now.

All the rules, and the known limits, are in [docs/SAFETY.md](docs/SAFETY.md) (Arabic).

## Commands

| Command | What it does | Changes the system? |
|---|---|---|
| `mahix list [text]` | Lists installed programs | No |
| `mahix leftovers <program>` | Shows what belongs to a program, and why | No |
| `mahix uninstall <program>` | Runs its uninstaller | Yes |
| `mahix clean <program>` | Previews the cleanup | No |
| `mahix clean <program> --yes` | Moves leftovers to quarantine | Yes, can be undone |
| `mahix history` | Lists past cleanups | No |
| `mahix restore <session>` | Undoes a cleanup | Yes |
| `mahix snapshot <file>` | Saves a picture of the system | No |
| `mahix diff <before> <after>` | Compares two pictures | No |

`list`, `leftovers`, `clean`, `history` and `diff` accept `--json`. Programs installed for all users need a terminal opened as administrator.

## Build

There is no release to download yet. With a current stable [Rust](https://rustup.rs) on 64-bit Windows:

```sh
cargo build --release
```

The program is then `target/release/mahix.exe`. To build from Linux, see [CONTRIBUTING.md](CONTRIBUTING.md).

## Status

- [x] Uninstall, leftovers, quarantine and undo, snapshots
- [ ] Microsoft Store, Steam and winget programs; services, shortcuts and scheduled tasks
- [ ] Tracing an installation, and cleaning from the trace
- [ ] Graphical interface in Arabic and English
- [ ] Signed installer

The full plan, with an honest comparison to Bulk Crap Uninstaller, is in [docs/DESIGN.md](docs/DESIGN.md) (Arabic).

## In this repository

| Folder | What it is |
|---|---|
| [`crates/core`](crates/core) | Every decision: matching, confidence, protection, quarantine |
| [`crates/windows`](crates/windows) | The registry, folders and uninstallers |
| [`crates/cli`](crates/cli) | The command line |
| [`tests`](tests) | The full cycle, on Windows and under Wine |

## Contributing

Bug reports, ideas and code are welcome: see [CONTRIBUTING.md](CONTRIBUTING.md). Report security
problems privately, as [SECURITY.md](SECURITY.md) explains.

## License

Mahix is made by [Samt Software Solutions](https://samt.qa) and released under the [MIT licence](LICENSE).
It is not affiliated with IObit or Bulk Crap Uninstaller.
