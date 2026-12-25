# Installations and sessions

**Status:** built, 2026-12-25. How Prelude finds files and decides whether a game is running.

## Find the files

Describe the game once. Use `Game::single` for one executable or `Game::new` for a starter and
a separate client. Paths are relative to the game root. Use `with_image` for other process names
that should mark the game busy.

| Starting point | What to call |
| --- | --- |
| Known root | `Game::at` checks the expected files there. |
| Possible parent folder | `Game::locate` checks the root first, then its immediate children. Ask the player to choose if several match. A file in place of a directory counts as missing. Access errors surface separately. |
| Steam | `Steam::system` searches common locations. `Steam::roots` accepts specific clients or libraries. Filter by app ID with `with_app` when possible. |
| Windows launcher | `records::Records::system` reads Epic and KRLauncher records. Use the directory methods for relocated records. For HoYoPlay, pass the publisher and title key to `records::hoyoplay` and check the result with `Game::at`. |

See [how to choose a Steam installation](INTEGRATIONS.md#choose-a-steam-installation).

## Choose a route

- `Install` identifies the game files. `Target` pairs them with Windows or a Proton prefix.
- `Route` selects who starts the game. `Launch::new` accepts a target and route and rejects
  mismatches during preparation. See [launcher options](INTEGRATIONS.md).
- `prepare()` checks the files and builds a command for inspection. Use `start()` to run it.
  Spawning the command yourself skips activity checks, consent handling and session tracking.

## Interpret the evidence

Prelude compares lowercased executable names. A match can come from another installation or prefix.
An empty scan means Prelude checked all visible processes and found no matching name.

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
   `Launch::bind` attaches it to one attempt. `start` consumes the bound request.
2. Check `Session::binding` and `Session::target` before accepting observations.
   Use `Handoff::observe_session` while you have the session. Calling `Session::observe` separately
   would create a second history.
3. Save `seen_client()` with that ID. After a restart, restore it with `Handoff::resume` and use
   `Handoff::observe`. A PID cannot restore the original handle. Never infer a sighting from a
   timeout or a wrapper exit.

Your application must serialize starts, persist pending requests and discard unused bound requests
before abandoning a launch. Prelude cannot revoke IDs. Run synchronous discovery and process scans
off the UI thread.
