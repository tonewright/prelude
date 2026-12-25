# Contributing to Prelude

**Status:** built, 2026-12-25. Local checks and commit conventions.

Use the pinned Rust toolchain, a native linker and Python 3.10+ on Windows or Linux x64.
Set `RUSTDOCFLAGS` to `-D warnings`. On Linux use `python3` and a filesystem that supports
symlinks, executable files and colons in filenames. Tests use disposable files.

```sh
python tools/checks.py
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo run --locked --example integration
cargo doc --locked --no-deps
cargo bench --locked --bench survey --no-run
cargo package --locked
```

Run `cargo package` from a clean checkout. On Linux also run `python3 tools/check_play.py`
to verify the README's UMU command. For performance changes, [benchmark](docs/COST.md)
before and after. Complete the [manual checks](docs/COMPATIBILITY.md#before-claiming-live-compatibility)
before claiming live support.

Keep code, tests and docs together. Use a Conventional Commit subject of at most 72 characters.
Explain the cause, impact and checks. End with `Release-note:` and `Reviewed:` trailers.
List only completed reviews.

Contributions follow the [Developer Certificate of Origin](https://developercertificate.org)
and [GPL-3.0-or-later](LICENSE). Preserve third-party notices. Exclude proprietary files,
personal records and credentials.
