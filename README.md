# Prelude

**Status:** partly built, 2026-12-25. Unreleased Rust library for Windows and Linux x64. Live Steam, UMU and Windows consent checks are pending.

Prelude gives a Rust launcher the code behind a **Play** button. It finds installed copies of a Windows game,
starts the copy the player chose and follows the game after its launcher exits. On Linux your launcher runs
natively and the game runs through Proton.

- **Find a game** by its executable paths. Search Steam libraries on either platform, read Windows launcher
  records or check a folder the player picked. Discovery leaves the files alone.
- **Start it** directly on Windows, through Steam on either platform, or through UMU with an existing Proton
  installation and prefix. Steam keeps control of the player's launch options.
- **Watch it** even when another tool started it. One process snapshot covers every game in your library.

You supply the game catalog and the UI. Prelude installs nothing and runs no service. It uses only the Rust
standard library on Linux, plus `windows-sys` and `serde_json` on Windows.

## Add a launcher

Run the [integration example](examples/integration.rs) on Windows or Linux. It creates a disposable game
folder, sends a request to a stand-in launcher and shows the result. It needs no game, Steam or Proton.

```sh
cargo run --locked --example integration
```

The example's `request` function is the adapter. Replace its arguments with your launcher's own interface.
The [integration guide](docs/INTEGRATIONS.md) covers custom commands, runner options and launchers that
already own startup.

## Try it without starting a game

From this checkout with Rust 1.95, run the [discovery example](examples/discover.rs). Replace `Game.exe`
with the executable name of a game you have installed.

```sh
cargo run --locked --example discover -- Game.exe
```

You get a count and the folders that match. Steam results include the app ID, library and, on Linux, the
expected prefix folder. Zero matches means no inspected record matched the layout. Check any reported
errors or use a folder directly.

For a game where `Start.exe` opens `Bin/Client.exe`, give both paths relative to the game folder.
If you know the Steam app ID, pass it last to skip unrelated manifests.

```sh
cargo run --locked --example discover -- Start.exe Bin/Client.exe 12345
```

## Add it to your launcher

With the two checkouts side by side, add this entry to your application's `Cargo.toml`.

```toml
[dependencies]
prelude-launch = { path = "../prelude" }
```

On Windows, start a game from a folder the player selected. `Game::at` checks both files. The starter
runs in the game folder by default. Use `Game::single("Game.exe")?` for a game with one executable.

```rust
use prelude_launch::{Game, Launch, Session};
use std::path::Path;

fn play(folder: &Path) -> Result<Session, Box<dyn std::error::Error>> {
    let game = Game::new("Start.exe", "Bin/Client.exe")?;
    let install = game.at(folder)?;
    Ok(Launch::windows(install).start()?)
}
```

For Steam, let the player choose from the matching installations. Keep each `Candidate` with its row in
the picker so the launch uses the same app ID and library.

```rust,no_run
use prelude_launch::{Game, Steam};

fn main() -> std::io::Result<()> {
    let game = Game::new("Start.exe", "Bin/Client.exe")?;
    let survey = Steam::system().discover(&game);
    for candidate in survey.games() {
        println!("{}  {}", candidate.app_id(), candidate.install().root().display());
    }
    for problem in survey.problems() {
        eprintln!("{}  {}", problem.path.display(), problem.error);
    }
    Ok(())
}
```

Pass absolute paths to the launcher programs. For UMU, choose the prefix and Proton build the player
already uses. Call `start()?` on the resulting request.

| To start through | Build the request with |
| --- | --- |
| Steam | `candidate.launch(steam_program)?` |
| UMU on Linux | `Launch::umu(install, Prefix::open(prefix)?, Umu::new(umu_run, proton_dir))` |

The [play example](examples/play.rs) can check a setup before you run anything. For example, on Linux
replace the paths below with your game folder, UMU program, Proton directory and prefix.

```sh
cargo run --locked --example play -- --check Start.exe Bin/Client.exe \
  "$HOME/Games/Example" umu "$HOME/.local/bin/umu-run" "$HOME/Proton" "$HOME/Prefixes/Example"
```

`--check` validates the files and prints the command. **Removing it starts the game.** Use only trusted
installations and programs. Run `cargo run --locked --example play -- --help` for the other routes.

## When is the game running?

Keep the `Session` returned by `start()`. On each refresh, call `Snapshot::capture()` once and pass the
snapshot to `session.observe(&snapshot)`. Steam can accept a request, exit and leave a gap before the game
appears. Prelude reports `Unknown` during that gap. Keep watching. Retrying immediately can launch a second copy.

Use `snapshot.activity(&game)` for a point-in-time check. A name match can cover multiple installations. See [session states](docs/BOUNDARIES.md) for what each observation establishes.

## After another launcher starts the game

Use [Handoff](docs/INTEGRATIONS.md) to track an external dispatch or resume a saved observation.
A successful empty scan establishes completion only after a distinct client has been seen. A live
Prelude session can also prove exit by a direct Windows client handle. Use the same snapshot for
all observers in a refresh.

## Reference

- [Platform support](docs/COMPATIBILITY.md) covers Windows consent, Steam, UMU, prefix paths and test coverage.
- [Performance](docs/COST.md) measures discovery and process checks. [Security](SECURITY.md) covers trusted input.
- Run `cargo doc --locked --no-deps --open` for the API. See [Contributing](CONTRIBUTING.md) and the [GPL-3.0-or-later license](LICENSE).
