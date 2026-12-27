<h1 align="center">Prelude</h1>

<p align="center">Find Windows games, start them and track the running client.</p>

<p align="center">
  <a href="https://github.com/tonewright/prelude/actions/workflows/check.yml"><img src="https://github.com/tonewright/prelude/actions/workflows/check.yml/badge.svg?branch=main&amp;event=push" alt="Check Prelude"></a>
  <img src="https://img.shields.io/badge/Windows%20%7C%20Linux-x64-d9c08a?labelColor=161920" alt="Windows and Linux x64">
  <a href="Cargo.toml"><img src="https://img.shields.io/badge/Rust-1.95%2B-d9c08a?labelColor=161920" alt="Rust 1.95 or later"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/licence-GPL--3.0--or--later-d9c08a?labelColor=161920" alt="GPL-3.0-or-later"></a>
</p>

<p align="center">
  <a href="#try-it-without-a-game">Try it</a> ·
  <a href="#library">Library</a> ·
  <a href="#find-a-game">Discovery</a> ·
  <a href="#track-the-client">Observation</a> ·
  <a href="#guides">Guides</a>
</p>

Prelude is a Rust library for launchers, mod managers and tools that read game files.
On Windows you can start a game directly or through Steam. On Linux your app runs
natively and the game runs through Proton with Steam, UMU or your own launcher.

Use discovery on its own to find the game folder. If another program starts the game,
you can [track the client](#track-the-client) without launching a second copy.

## Try it without a game

With Rust 1.95 and a native linker, run the [launcher example](examples/integration.rs).

```sh
git clone https://github.com/tonewright/prelude.git
cd prelude
cargo run --locked --example integration
```

The example sends a temporary game path to a test launcher. It ends with `Unknown`.
The launcher accepted the request and exited before Prelude saw a client.

## Library

Add the tagged release to your project. To pin a specific commit, replace
`--tag v0.1.0` with `--rev` and the full commit hash.

```sh
cargo add prelude-launch --git https://github.com/tonewright/prelude --tag v0.1.0
```

If you use [Backline](https://github.com/tonewright/backline), import
`backline_deploy::prelude` to share its exact types and revision.

Describe the starter and client relative to the game folder. For a single executable,
use `Game::single("Game.exe")?`. This example checks activity before inspecting files
and returns a Windows launch request for your app to review.

```rust
use prelude_launch::{Activity, Game, Launch, Snapshot};
use std::path::Path;

fn windows_request(root: &Path) -> std::io::Result<Launch> {
    let game = Game::new("Start.exe", "Bin/Client.exe")?;
    if Snapshot::capture().activity(&game) != Activity::Idle {
        return Err(std::io::Error::other("cannot confirm the game is idle"));
    }
    let files = game.at(root)?;
    Ok(Launch::windows(files))
}
```

`GameFiles` holds the checked folder and executable layout. A `LaunchTarget` pairs
those files with Windows or a particular Proton prefix. `Launch` selects the program
and arguments. Inspect the command with `prepare()` and call `start()` once to run it.

## Find a game

The [discovery example](examples/discover.rs) searches Steam libraries and, on
Windows, Epic and KRLauncher records. Supply one executable or a starter, client
and optional Steam app ID.

```sh
cargo run --locked --example discover -- Game.exe
cargo run --locked --example discover -- Start.exe Bin/Client.exe 12345
```

Steam and Epic check the recorded directory by default. If a launcher keeps the
game in a subfolder, [opt in to one-level discovery](docs/BOUNDARIES.md#search-one-level-below-a-store-record).
Review the reported problems as well as the matches.

## Track the client

Keep the `Session` returned by `start()`. Capture one `Snapshot` per refresh and pass it
to `session.observe(&snapshot)`. A launcher can exit while the client is still starting.
If the result is `Unknown`, keep watching. Retrying could start a second copy.

For an external launch, keep one [`Handoff`](docs/INTEGRATIONS.md#when-another-tool-already-owns-startup)
per attempt. Your app coordinates file access. A snapshot only covers visible processes.

## Guides

| Task | Guide |
| --- | --- |
| Find files and protect reads | [Discovery and guards](docs/BOUNDARIES.md#find-the-files) |
| Keep the selected Steam library and prefix | [Steam installations](docs/INTEGRATIONS.md#choose-a-steam-installation) |
| Check a Proton command without starting the game | [UMU example](docs/INTEGRATIONS.md#use-a-different-proton-build) |
| Add a launcher with its own arguments | [Custom integration](docs/INTEGRATIONS.md#add-a-program-with-its-own-command-line) |
| Resume tracking after a restart | [Launch history](docs/BOUNDARIES.md#resume-observation-after-a-restart) |

## Project

[Documentation](DECISIONS.md) · [Platform support](docs/COMPATIBILITY.md) ·
[Benchmarks](docs/COST.md) · [Changelog](CHANGELOG.md) · [Contributing](CONTRIBUTING.md) ·
[Security](SECURITY.md)

Licensed under [GPL-3.0-or-later](LICENSE).
