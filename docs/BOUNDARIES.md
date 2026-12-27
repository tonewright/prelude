# Installations and sessions

## Find the files

Describe the game once. Use `Game::single` for one executable or `Game::new` for a starter and
a separate client. Paths are relative to the game root. Use `with_image` for other process names
that should mark the game busy.

Check `Snapshot::capture().activity(&game)` before looking up files. Proceed only on `Idle`.
`Game::at` and `Game::locate` return `GameFiles`. For Steam, use `candidate.install()`.
For a Windows record match, use `record.install`. Use `root()` for the canonical host directory
and `executable(Entry::Client)` for the client path. These checks do not reserve the
directory. Call `validate()` to recheck the files before a later read.

| Starting point | What to call |
| --- | --- |
| Known root | `Game::at` checks the expected files there. |
| Possible parent folder | `Game::locate` checks the root first, then its immediate children. Ask the player to choose if several match. A file in place of a directory counts as missing. Access errors surface separately. |
| Steam | `Steam::system` searches common locations. `Steam::roots` accepts specific clients or libraries. Filter by app ID with `with_app` when possible. |
| Windows launcher | `records::Records::system` reads Epic and KRLauncher records. Use the directory methods for relocated records. For HoYoPlay, pass the publisher and title key to `records::hoyoplay` and check the result with `Game::at`. |

See [how to choose a Steam installation](INTEGRATIONS.md#choose-a-steam-installation).

For shared installations use `Game::at_guarded`, `Game::locate_guarded` or
`Steam::discover_guarded`. On Windows use `Records::system_guarded`,
`epic_in_guarded` or `kuro_in_guarded`.
Acquire a survey-wide lease first if even resolving directory names needs protection.
The callback runs after canonicalization and before Prelude checks the executables.
Return a read guard or an error. Folder searches hold the parent's guard while checking
children. Each guard must cover the executable paths beneath that root, including internal
links. Steam and Windows record surveys report refused guards in their problems lists.
Renew the guard before reading any result. Manifest reads happen before the callback.

## Search one level below a store record

Steam and Epic check the recorded directory by default. Choose `Search::OneLevel` when
the store may have installed a launcher with the game in a separate subfolder.

```rust,no_run
use prelude_launch::{Activity, Game, Search, Snapshot, Steam};
use std::num::NonZeroU32;

fn main() -> std::io::Result<()> {
    let game = Game::single("Title.exe")?;
    if Snapshot::capture().activity(&game) != Activity::Idle {
        return Err(std::io::Error::other("cannot confirm the game is idle"));
    }
    let steam = Steam::system()
        .with_app(NonZeroU32::new(12345).unwrap())
        .with_search(Search::OneLevel);
    let survey = steam.discover(&game);
    println!("Steam matches: {}, problems: {}", survey.games().len(), survey.problems().len());

    #[cfg(windows)]
    {
        let mut records = prelude_launch::records::Records::default();
        records.epic_in_with(&game, std::path::Path::new("Manifests"), Search::OneLevel);
        println!("Epic matches: {}, problems: {}", records.games.len(), records.problems.len());
    }
    Ok(())
}
```

Replace `12345` with the Steam app ID and `Manifests` with the Epic manifest directory.
For standard Windows locations, `Records::system_guarded(&game, Search::OneLevel, acquire)`
applies the same search to Epic and takes a read lease from your `acquire` function.

A direct match wins. Otherwise only one matching immediate child qualifies. Linked
child directories are skipped. Multiple matches or no match produce a problem for
that record. Filter Steam by app ID when possible to avoid checking unrelated games.
KRLauncher keeps its existing one-level search and skips unrelated layouts.

Nested Steam matches are for inspection. Check [the selected Steam route](INTEGRATIONS.md#choose-a-steam-installation)
before offering a launch.

## Choose a route

- Use `LaunchTarget::windows(files)` or `LaunchTarget::proton(files, prefix)`.
  Two targets can share the same files while using different prefixes.
- `Route` selects who starts the game. `Launch::new` accepts a target and route and rejects
  mismatches during preparation. See [launcher options](INTEGRATIONS.md).
- `prepare()` checks the files and builds a command for inspection. Use `start()` to run it.
  Spawning the command yourself skips activity checks, consent handling and session tracking.
- Review `route()`, `selected_entry()` and `requests_consent()` alongside that command.
  `game_arguments()` returns the tokens supplied to Windows or UMU. For Steam, custom
  launchers and raw Windows tails, require separate evidence of the effective options.

## Interpret the evidence

Prelude compares lowercased executable names. A match can come from another installation or prefix.
An empty scan means Prelude checked all visible processes and found no matching name.
Treat `Running` as a reason to defer file changes. Check `Handoff::seen_client()` for a
distinct client image. On Linux a thread label alone can keep the game busy. It cannot
confirm a client because a wrapper can rename its thread or have its name shortened.

| What Prelude sees | Activity |
| --- | --- |
| Any matching name, including a wrapper | `Running` |
| Incomplete scan without a match | `Unknown` |
| Empty scan, direct Windows client handle | `Running` until exit, then `Idle`. A failed handle query gives `Unknown`. |
| Empty scan after seeing a distinct client | `Idle` |
| Empty scan, client never seen, launcher still running | `Starting` |
| Empty scan, client never seen, launcher exited or external | `Unknown` |
| Empty snapshot with no launch history | `Idle` |

Only a direct Windows client handle can prove that a client exited between scans.
If `Play.exe` starts `bin/Play.exe`, the shared name cannot prove which process ran.
A later empty scan leaves that launch unresolved.

`dispatcher_exit` polls the program Prelude started. `wait_dispatcher` blocks until that program
exits. A wrapper can exit before the game appears or outlive it. Keep polling the session.
Use `terminate_client` only for a direct Windows client and only with the user's permission.

Dropping a session leaves its child running. On Unix, normal polling or waiting reaps the child.
An early drop tries to start a waiting thread. If thread creation fails, the child may remain
unreaped until its parent exits.

## Resume observation after a restart

For a standalone launch, use `Session::observe`. If another process may take over, keep **one**
[`Handoff` per launch](INTEGRATIONS.md#when-another-tool-already-owns-startup).

1. Check `Launch::target` against the selected game and prefix. Save a fresh, private dispatch ID.
   `Launch::bind` attaches it to one attempt. With `bind_tagged`, also supply a fresh
   private value and check `Session::binding_tag` before using handle evidence. This
   distinguishes attempts even if a caller reuses the recovery ID. `BoundLaunch::start` consumes the request.
2. Check `Session::binding` and `Session::target` before accepting observations.
   Use `Handoff::observe_session` while you have the session. Calling `Session::observe` separately
   would create a second history. If you already started with `Session::observe`, take
   `session.handoff()` once and continue with that copy alone. It includes sightings
   from the session's own observations, never a process handle.
3. Save `seen_client()` with that ID. After a restart, restore it with `Handoff::resume` and use
   `Handoff::observe`. A PID cannot restore the original handle. Never infer a sighting from a
   timeout or a wrapper exit.

Your application must serialize starts, persist pending requests and discard unused bound requests
before abandoning a launch. Prelude cannot revoke IDs. Run synchronous discovery and process scans
off the UI thread.
