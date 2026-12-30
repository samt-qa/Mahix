# Contributing to Zalix

Thanks for helping. Bug reports, translations, docs and code are all welcome, in English or
Arabic. For more than a small fix, please open an issue first. See also the
[code of conduct](CODE_OF_CONDUCT.md).

## Setting up

You need a current stable Rust. On Windows:

```sh
cargo test --workspace
cargo build --release
./tests/e2e.ps1   # as administrator, on a test machine only
```

On Linux, with `mingw-w64`, Wine and the `x86_64-pc-windows-gnu` target:

```sh
cargo test -p zalix-core
cargo build --release --target x86_64-pc-windows-gnu && tests/e2e.sh
```

## Where things go

- `crates/core` makes every **decision**: what belongs to a program, what is safe. No Windows calls.
- `crates/windows` does the **work**: registry, folders, running uninstallers. No safety decisions.
- `crates/cli` is the command line.

## Before a pull request

- `cargo fmt --all`, `cargo clippy --workspace` and `cargo test --workspace` are clean.
- A bug fix or a new behaviour comes with a test.
- Nothing weakens [the safety rules](docs/SAFETY.md). Leaving a file behind is better than taking a wrong one.
- **No code copied from other uninstallers.**

Try changes in a virtual machine, not on a computer you depend on.
