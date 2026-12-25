# Contributing to Prelude

**Status:** built, 2026-12-25. Local checks, review and commit conventions.

Use the pinned Rust toolchain, Python 3.10 or later and the normal native linker on Windows x64 or Linux x64.
On Linux, use a target directory that supports Unix symlinks, executable files and colons in filenames.
No game, launcher account or graphics device is needed.

```sh
python tools/checks.py
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo run --locked --example integration
cargo doc --locked --no-deps
cargo bench --locked --bench survey --no-run
cargo package --locked
```

On Linux, run `python3 tools/check_play.py` to test the README's UMU command with disposable files.
Set `RUSTDOCFLAGS` to `-D warnings`. Run packaging from a clean checkout. For a cost change, measure the
[benchmark](docs/COST.md) before and after. A change to a real launch path also needs the relevant
[manual check](docs/COMPATIBILITY.md) before claiming live support.

Keep a change, its tests and documentation together. A Conventional Commit subject fits in 72 characters.
Explain the cause, client impact and evidence in the body. End with `Release-note:` and `Reviewed:`
trailers. List only reviews that took place.

By contributing you confirm the [Developer Certificate of Origin](https://developercertificate.org)
and agree to [GPL-3.0-or-later](LICENSE). Keep third-party notices intact. Do not include proprietary
game files, personal records or credentials.
