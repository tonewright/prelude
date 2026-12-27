# Prelude

Prelude is a Rust library for finding, starting and tracking Windows games on x64 Windows and Linux.
On Linux your launcher runs natively and the game runs through Proton.

Choose [Windows, Steam, UMU or a custom launcher](docs/INTEGRATIONS.md). If another program
already starts the game, [track it](#track-the-game) without starting a second copy.

## Try it without a game

With Rust 1.95 and a native linker, run the [launcher example](examples/integration.rs).

```sh
git clone https://github.com/tonewright/prelude.git
cd prelude
cargo run --locked --example integration
```

The example sends a temporary game path to a test launcher. Expect `Unknown` when it exits.
The launcher received the request, but no game process appeared.

## Find an installed game

The [discovery example](examples/discover.rs) reads Steam libraries and Windows launcher records.
Replace the names below with paths relative to your game folder.

```sh
# One executable
cargo run --locked --example discover -- Game.exe

# A starter, a separate client and an optional Steam app ID
cargo run --locked --example discover -- Start.exe Bin/Client.exe 12345
```

If nothing matches, check the reported errors. For a known folder, use `Game::at`.
Steam and Epic check the recorded folder by default. To include a game inside a launcher
folder, [opt in to one-level discovery](docs/BOUNDARIES.md#search-one-level-below-a-store-record).

The discovery and play examples stop before inspecting game files if activity is unknown
or a matching process is running.

## Add Prelude to a Rust project

Add this Git dependency to your app's `Cargo.toml`. Prelude is not on crates.io.

```toml
[dependencies]
prelude-launch = { git = "https://github.com/tonewright/prelude" }
```

Commit your application's `Cargo.lock` or pin a tested Git commit with `rev`.
For a local checkout beside your project, use `prelude-launch = { path = "../prelude" }`.

If you already use [Backline](https://github.com/tonewright/backline), import
`backline_deploy::prelude` instead. This keeps both libraries on the same Rust types.

This Windows example checks activity before inspecting either executable.
For a single executable, use `Game::single("Game.exe")?`.

```rust
use prelude_launch::{Activity, Game, Launch, Session, Snapshot};
use std::path::Path;

fn play(folder: &Path) -> Result<Session, Box<dyn std::error::Error>> {
    let game = Game::new("Start.exe", "Bin/Client.exe")?;
    if Snapshot::capture().activity(&game) != Activity::Idle {
        return Err("cannot confirm the game is idle".into());
    }
    let install = game.at(folder)?;
    Ok(Launch::windows(install).start()?)
}
```

| Launch method | Build the request |
| --- | --- |
| Steam | Keep the player's [selected candidate](docs/INTEGRATIONS.md#choose-a-steam-installation) and call `candidate.launch(steam_program)?`. |
| UMU on Linux | Pass the existing prefix and Proton build to [`Launch::umu`](docs/INTEGRATIONS.md#use-a-different-proton-build). |
| Another program | Write a [`Launch::via` adapter](docs/INTEGRATIONS.md#add-a-program-with-its-own-command-line). |

Use trusted absolute paths. On Linux, check a UMU command with the [play example](examples/play.rs).

```sh
cargo run --locked --example play -- --check Start.exe Bin/Client.exe \
  "$HOME/Games/Example" umu "$HOME/.local/bin/umu-run" "$HOME/Proton" "$HOME/Prefixes/Example"
```

**Removing `--check` starts the game.** Run `cargo run --locked --example play -- --help` for other routes.

## Track the game

Keep the `Session` returned by `start()`. Call `Snapshot::capture()` once per refresh and pass it
to `session.observe(&snapshot)`. A launcher can exit before the game appears. If you see `Unknown`,
keep watching. Retrying could start a second copy. A snapshot only covers visible processes.
Your application must still coordinate access to game files.

Use [`Handoff`](docs/INTEGRATIONS.md#when-another-tool-already-owns-startup) for external launches
or restart recovery. See [session states](docs/BOUNDARIES.md#interpret-the-evidence) for the full rules.

## Reference

Run `cargo doc --locked --no-deps --open` for the API.
[Platform support](docs/COMPATIBILITY.md) · [Performance](docs/COST.md) · [Security](SECURITY.md) ·
[Contributing](CONTRIBUTING.md) · [GPL-3.0-or-later](LICENSE)
