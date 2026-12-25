# Prelude

**Status:** partly built, 2026-12-25. Unreleased. Live Steam, UMU and Windows consent checks are pending.

Prelude is a Rust library for finding, starting and tracking Windows games. It supports
Windows and Linux on x64. On Linux, your launcher runs natively and the game runs through Proton.

You supply the game's executable names and choose the installation. Prelude can start it directly
on Windows, through Steam, or through UMU on Linux. If another launcher starts the game, you can
use Prelude just to watch it.

## Try it without a game

With Rust 1.95, run the [launcher example](examples/integration.rs) from this checkout.

```sh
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

## Add Prelude to a Rust project

If the two projects share a parent folder, add this to your app's `Cargo.toml`.

```toml
[dependencies]
prelude-launch = { path = "../prelude" }
```

This Windows example checks both executables and starts the game from its root folder.
For a single executable, use `Game::single("Game.exe")?`.

```rust
use prelude_launch::{Game, Launch, Session};
use std::path::Path;

fn play(folder: &Path) -> Result<Session, Box<dyn std::error::Error>> {
    let game = Game::new("Start.exe", "Bin/Client.exe")?;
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
keep watching. Retrying could start a second copy.

Use [`Handoff`](docs/INTEGRATIONS.md#when-another-tool-already-owns-startup) for external launches
or restart recovery. See [session states](docs/BOUNDARIES.md#interpret-the-evidence) for the full rules.

## Reference

Run `cargo doc --locked --no-deps --open` for the API.
[Platform support](docs/COMPATIBILITY.md) · [Performance](docs/COST.md) · [Security](SECURITY.md) ·
[Contributing](CONTRIBUTING.md) · [GPL-3.0-or-later](LICENSE)
