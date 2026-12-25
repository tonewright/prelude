# Integrate another launcher

**Status:** built, 2026-12-25. Public Rust interfaces for independent launchers. The examples use controlled programs on Windows and Linux.

Decide who owns the start. Only one program should issue it.

| What you have | What to use |
| --- | --- |
| A manager already starting the game | `Game` and `Snapshot` for observation, `Prefix` for guest paths |
| A game registered with Steam | `Candidate::launch`. Steam owns the compatibility tool and its launch options. |
| A Proton build and a non-Steam title | `Launch::umu` with the selected build and prefix |
| A program with its own command line | `Launch::via` with an adapter in your project |

## Add a program with its own command line

Run `cargo run --locked --example integration`. Open [the adapter](../examples/integration.rs) and
[the stand-in launcher](../examples/integration/demo.rs) side by side. They compile against the same
public API available to a separate crate. No launcher is registered inside Prelude.

The example program expects `--open` followed by a host executable path. On Linux it also accepts
`--prefix` followed by the host prefix path. Its profile comes from a child variable. These names
belong to the example program. Replace them with the options your launcher understands.

1. Read the selected record with your manager's own reader. Keep its identity and the player's choice.
   Supply the game's relative executable paths to `Game`.
2. Check activity first if the game folder must remain untouched. Only inspect the installation when your
   application permits it. Use `Game::at` on the selected folder and construct `Target::windows` or
   `Target::proton` with the chosen prefix.
3. Build the command in one function. Use `Launch::via(target, program)` with an absolute, trusted program
   path. Supply each argument separately. For a profile-based launcher, confirm the profile points to
   the same installation and prefix. Prelude cannot infer that relationship from a private ID.
4. Use `prepare()` for inspection and `start()` to request the launch. The latter checks activity,
   revalidates the target and checks activity again. Keep the returned `Session` in the caller.

`via` defaults to the installation root as working directory. `current_dir` accepts an existing absolute
directory, including one outside the installation. Prelude supplies exactly your arguments. It adds
no executable, prefix, user or game ID. Select a client by passing its path in the launcher's own syntax.
The `entry` switch, Windows raw command tail, consent fallback and forced client termination are for
other routes. A custom launcher must handle its own permissions.

The demo waits for its short-lived receiver. It ends with `Unknown` because the receiver launches no
client. In a real manager, keep polling `session.observe(&snapshot)` while the launcher is still alive.
Waiting for the dispatcher first can block as long as the game runs. See [session states](BOUNDARIES.md).

## Use a different Proton build

For Steam, let the player select the compatibility tool in Steam. A launch by app ID cannot promise to
forward new environment variables to an existing Steam process. Prelude rejects child variables and
extra game arguments on this route. Preserve the player's settings.

For a non-Steam title, pass an absolute `umu-run` path, an installed build directory containing `proton`
and the existing prefix. [UMU](https://github.com/Open-Wine-Components/umu-launcher) launches the game.
The adapter can pass an option supported by the selected runner for this launch alone.

```rust
use prelude_launch::{Install, Launch, Prefix, Umu};
use std::path::Path;

fn request(install: Install, prefix: Prefix, umu: &Path, build: &Path) -> Launch {
    let runner = Umu::new(umu, build);
    Launch::umu(install, prefix, runner)
        .env("DEMO_PROFILE", "Player One")
        .env_remove("DEMO_TRACE")
        .arg("--windowed")
}
```

`DEMO_PROFILE` and `DEMO_TRACE` illustrate an adapter's private options. Choose options from the
actual program's documentation. Child variables never change the parent process. Edits are applied
in order using the host's variable name rules. For UMU, use `Prefix`, `Umu::new`, `game_id` and `store`
to set `WINEPREFIX`, `PROTONPATH`, `GAMEID` and `STORE`. Variable edits cannot replace or remove these fields.

## When another tool already owns startup

Observe the game's image names without probing its installation or prefix. Share a fresh snapshot across
all the games in a refresh. An existing monitor can supply a complete list with `Snapshot::from_names`
or a failure with `Snapshot::failed`.

```rust
use prelude_launch::{Activity, Snapshot};

fn may_inspect(snapshot: &Snapshot) -> bool {
    snapshot.activity_for_names(&["Start.exe", "Client.exe"]) == Activity::Idle
}
```

Use this check alongside the caller's pending state and file guards. A name match cannot identify
a particular prefix. An idle sample alone cannot prove that a launcher has finished starting a game.
A launch owned by another tool has no Prelude receipt. `Route::External` refuses dispatch.

After dispatch, track the specific handoff. This example uses two separate polling calls with the
saved observation between them. The caller persists that observation alongside its own launch ID.

```rust
use prelude_launch::{Activity, Game, Handoff, Snapshot};

let game = Game::new("Start.exe", "bin/Client.exe")?;
let mut launch = Handoff::new();
let empty = Snapshot::from_names([] as [&str; 0]);
assert_eq!(launch.observe(&game, &empty), Activity::Unknown);
let running = Snapshot::from_names(["Client.exe"]);
assert_eq!(launch.observe(&game, &running), Activity::Running);

let mut resumed = Handoff::resume(launch.seen_client());
assert_eq!(resumed.observe(&game, &empty), Activity::Idle);
# Ok::<(), std::io::Error>(())
```

When you own a Prelude session, pass it to `handoff.observe_session(&mut session, &snapshot)`
to include handle evidence. See [the ownership rules](BOUNDARIES.md) before persisting a handoff.

On Linux, `Prefix::open` reads the existing drive mappings. Use `guest` to translate an existing host
path and `host` to check what the guest path resolves to. `roaming(user)` and `local(user)` resolve
existing guest data folders. The manager selects the guest user. Prelude never creates a prefix, changes
the game's files or installs a runtime. A separate application owns any preparation, file ownership,
settings and interprocess protocol. A non-Rust tool needs that application's public interface to
request those operations.
