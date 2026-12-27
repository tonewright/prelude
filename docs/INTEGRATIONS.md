# Integrate a launcher

Choose one program to start the game.

| Who starts it? | Prelude API |
| --- | --- |
| Your Windows app | `Launch::windows(files)` |
| Steam | `candidate.launch(steam_program)?` |
| UMU on Linux | `Launch::umu(files, prefix, runner)` |
| A program with its own command line | `Launch::via(target, program)` |
| Another tool already handling startup | `Snapshot` and `Handoff`. `Route::External` refuses dispatch. |

## Add a program with its own command line

Run `cargo run --locked --example integration`. Compare the [adapter](../examples/integration.rs)
with the [test launcher](../examples/integration/demo.rs). Put the adapter in your application.

The test launcher takes `--open` and an executable path. On Linux it also takes `--prefix` and a
host path. It reads the profile from `DEMO_PROFILE`. Replace these with your launcher's options.

```rust
use prelude_launch::{Entry, Launch, LaunchTarget};
use std::path::Path;

fn request(target: LaunchTarget, program: &Path) -> Launch {
    let starter = target.install().executable(Entry::Starter);
    let prefix = target.prefix().map(|p| p.root().to_owned());
    let mut launch = Launch::via(target, program)
        .arg("--open").arg(starter)
        .env("DEMO_PROFILE", "Player One");
    if let Some(prefix) = prefix {
        launch = launch.arg("--prefix").arg(prefix);
    }
    launch
}
```

1. Check activity before reading game files. Validate the selected folder with `Game::at`
   and build `LaunchTarget::windows` or `LaunchTarget::proton`.
2. Pass a trusted absolute program path and one argument at a time. `via` adds no arguments.
   If your launcher takes a profile ID, verify the installation and prefix yourself.
3. Inspect with `prepare()`. Call `start()` once and poll `session.observe(&snapshot)`.
   Waiting for the launcher to exit first can miss the whole session.

The working directory defaults to the game root. `current_dir` accepts any existing absolute folder.
Custom launchers handle their own permissions and shutdown. The entry switch, Windows raw command
tail, consent fallback and forced client termination are unavailable through `via`.

## Choose a Steam installation

A Steam client can manage several libraries. Check both matches and errors.

```rust,no_run
use prelude_launch::{Activity, Game, Snapshot, Steam};

fn main() -> std::io::Result<()> {
    let game = Game::new("Start.exe", "Bin/Client.exe")?;
    if Snapshot::capture().activity(&game) != Activity::Idle {
        return Err(std::io::Error::other("cannot confirm the game is idle"));
    }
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

Keep each `Candidate` with its picker row. Compare `candidate.library()` with the canonical path
of the selected library. Several records may refer to the same folder. Retain the selected
candidate, route and target together. On Linux, compare the selected prefix and drive
mappings even when two candidates share the same installation. A process name cannot
identify the prefix or verify that the directory has stayed the same.

If you [search subfolders](BOUNDARIES.md#search-one-level-below-a-store-record), check
`candidate.is_nested()` before offering a Steam launch. Nested matches are for inspection.
Steam takes only an app ID, so `prepare()` rejects a nested match.

## Use a different Proton build

**Steam** controls the compatibility tool and launch options. Configure both in Steam.
Prelude rejects extra arguments and child environment edits on this route. An existing Steam
process might never receive them.

**[UMU](https://github.com/Open-Wine-Components/umu-launcher)** takes an absolute `umu-run` path,
an installed build containing `proton` and an existing prefix.

```rust
use prelude_launch::{GameFiles, Launch, Prefix, Umu};
use std::path::Path;

fn request(files: GameFiles, prefix: Prefix, umu: &Path, build: &Path) -> Launch {
    let runner = Umu::new(umu, build);
    Launch::umu(files, prefix, runner)
        .env("DEMO_PROFILE", "Player One")
        .env_remove("DEMO_TRACE")
        .arg("--windowed")
}
```

The `DEMO_` variables illustrate per-launch settings. Edits apply in order to the child only,
using host naming rules. Set `WINEPREFIX`, `PROTONPATH`, `GAMEID` and `STORE` through `Prefix`,
`Umu::new`, `game_id` and `store` respectively. Environment edits cannot override those four.

Use [`Prefix::guest` and `Prefix::host`](COMPATIBILITY.md#linux-and-proton) to check drive mappings.
The manager chooses the guest user for `roaming(user)` and `local(user)`.

Check the command with the [play example](../examples/play.rs). Use trusted absolute paths.

```sh
cargo run --locked --example play -- --check Start.exe Bin/Client.exe \
  "$HOME/Games/Example" umu "$HOME/.local/bin/umu-run" "$HOME/Proton" "$HOME/Prefixes/Example"
```

**Removing `--check` starts the game.** Run `cargo run --locked --example play -- --help` for other routes.

## When another tool already owns startup

Share one fresh snapshot across games. Use `Snapshot::from_names` only with a complete
survey of full image basenames. If your monitor only has shortened names or an incomplete
survey, use `Snapshot::failed` or capture a fresh snapshot with Prelude.

```rust
use prelude_launch::{Activity, Snapshot};

fn no_matching_process(snapshot: &Snapshot) -> bool {
    snapshot.activity_for_names(&["Start.exe", "Client.exe"]) == Activity::Idle
}
```

Check pending requests and file locks separately. An empty snapshot can fall between a launcher
exiting and the client starting.

After dispatch, track that gap with `Handoff`. Save the client sighting with the launch ID.

```rust
use prelude_launch::{Activity, Game, Handoff, Snapshot};

fn main() -> std::io::Result<()> {
    let game = Game::new("Start.exe", "bin/Client.exe")?;
    let mut launch = Handoff::new();
    let wrapper = Snapshot::from_names(["Start.exe"]);
    assert_eq!(launch.observe(&game, &wrapper), Activity::Running);
    assert!(!launch.seen_client());

    let empty = Snapshot::from_names([] as [&str; 0]);
    assert_eq!(launch.observe(&game, &empty), Activity::Unknown);
    let running = Snapshot::from_names(["Client.exe"]);
    assert_eq!(launch.observe(&game, &running), Activity::Running);
    assert!(launch.seen_client());

    let mut resumed = Handoff::resume(launch.seen_client());
    assert_eq!(resumed.observe(&game, &empty), Activity::Idle);
    Ok(())
}
```

If you also have a Prelude session, use `handoff.observe_session(&mut session, &snapshot)`
to include its process handle. See [restart recovery](BOUNDARIES.md#resume-observation-after-a-restart).
