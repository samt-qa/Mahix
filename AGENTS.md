# For coding agents

Read [docs/HANDOFF.md](docs/HANDOFF.md) first (Arabic): state, traps already found, and what is next.
Then [docs/SAFETY.md](docs/SAFETY.md). Its rules are not negotiable: this program moves people's files.

- Safety decisions live only in `crates/core`; calls to Windows only in `crates/windows`.
- Before each push: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo test --workspace`, and an end-to-end test (`tests/e2e.ps1` or `tests/e2e.sh`).
- Update the Markdown documents before the code, and `docs/HANDOFF.md` at the end of each stage.
- Never copy code from other uninstallers.
- Do not run `clean --yes` or `tests/e2e.ps1` on a computer someone depends on.
