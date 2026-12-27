# Contributing to Prelude

Use the pinned Rust toolchain, Git and a native linker on Windows or Linux x64.
Set `RUSTDOCFLAGS` to `-D warnings`. On Linux also use Python 3.10+ and a filesystem that
supports symlinks, executable files and colons in filenames. Tests use disposable files.

```sh
cargo test --locked --manifest-path tools/checks/Cargo.toml
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo run --locked --example integration
cargo doc --locked --no-deps
cargo bench --locked --bench survey --no-run
cargo package --locked
```

The first command checks [the rules](CLAUDE.md) with [Metronome](https://github.com/tonewright/metronome).
Run `cargo package` from a clean checkout. On Linux also run `python3 tools/check_play.py`
to check the [UMU command](docs/INTEGRATIONS.md#use-a-different-proton-build) and how the examples handle a running game.
For performance changes, [benchmark](docs/COST.md)
before and after. Complete the [manual checks](docs/COMPATIBILITY.md#before-claiming-live-compatibility)
before claiming live support.

Keep code, tests and docs together. Use a Conventional Commit subject of at most 72 characters.
Explain the cause, impact and checks. End with `Release-note:` and `Reviewed:` trailers.
List only completed reviews.

Contributions follow the [Developer Certificate of Origin](https://developercertificate.org)
and [GPL-3.0-or-later](LICENSE). Preserve third-party notices. Exclude proprietary files,
personal records and credentials.
