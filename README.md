# Prelude

**Status:** partly built, 2026-12-25. Native Windows and Linux code tested locally. Live Steam, UMU and Windows consent checks are pending.

Prelude is a Rust library for launching Windows games from Windows or Linux. Give it the relative paths of a
starter and client, choose an installation, then decide who should start it. A native Linux caller can use an
existing Proton setup without running the caller itself under Wine.

| Route | Selection | Who starts the game |
| --- | --- | --- |
| Windows | A validated installation, starter or client | Windows, with optional consent handling |
| Steam | A matching manifest and an absolute Steam program path | Steam on Windows, or Steam with the user's Proton settings on Linux |
| UMU | An existing prefix, installed Proton directory and absolute `umu-run` path | UMU on Linux |
| External | Any installation observed by the caller | The user or another launcher |

Discovery is read-only. Prelude has no game catalog, installer, background service or network client.
It has zero Linux dependencies beyond Rust's standard library. Windows uses `windows-sys` and `serde_json`.

## Start here

Use Rust 1.95.0. In a sibling project, add `prelude-launch = { path = "../prelude" }` to `[dependencies]`.
The crate is unpublished. The following function starts a Steam app the user has selected.

```rust
use prelude_launch::{Candidate, Session};
use std::path::Path;

fn play(choice: &Candidate, steam: &Path) -> Result<Session, Box<dyn std::error::Error>> {
    Ok(choice.launch(steam)?.start()?)
}
```

Run the read-only [discovery example](examples/discover.rs) with the two relative executable paths.
Use the same path twice for a game with no wrapper. Supply the numeric Steam app ID as a third argument to skip
unrelated manifests.

```sh
cargo run --locked --example discover -- Start.exe Bin/Client.exe
cargo doc --locked --no-deps --open
```

The [play example](examples/play.rs) **starts a real program**. Replace each placeholder with a trusted path or ID.
Use an absolute program path and an existing installation. `LIBRARY` is the folder containing `steamapps`.

```text
cargo run --locked --example play -- Start.exe Bin/Client.exe ROOT windows
cargo run --locked --example play -- Start.exe Bin/Client.exe ROOT steam STEAM_PROGRAM LIBRARY APP_ID
cargo run --locked --example play -- Start.exe Bin/Client.exe ROOT umu UMU_PROGRAM PROTON_DIR PREFIX
```

## Keep the receipt

`Launch::start` checks visible processes and revalidates the files before dispatch. Keep its `Session` while
the launcher hands off to the game. Share one `Snapshot::capture()` across all your games per refresh and call
`session.observe(&snapshot)`. A wrapper can exit successfully before its client starts. In that gap Prelude reports
`Unknown`. An application should keep the request pending and continue observing.

See [platform coverage](docs/COMPATIBILITY.md), [ownership and lifecycle](docs/BOUNDARIES.md),
[performance](docs/COST.md), [security](SECURITY.md) and [contributing](CONTRIBUTING.md).
[GPL-3.0-or-later](LICENSE).
