# Ownership and lifecycle

**Status:** built, 2026-12-25. Public types, their owners and the evidence each provides.

## Find the files

1. Use `Game::single` for a single executable or `Game::new` for a starter and a client. Give paths relative
   to one folder. Use `with_image` for additional names that mean the installation is busy.
   The caller owns title IDs, arguments, rendering choices, settings and policies.
2. Use `Game::at` for a recorded folder. `Game::locate` also checks immediate child directories if the folder
   itself lacks the expected layout. A file in place of a directory counts as a missing layout. Permission
   errors still surface. Multiple matching children require an explicit choice.
3. `Steam::roots` takes one or more libraries or clients. `Steam::system` uses common existing locations.
   Supply `with_app` whenever possible. Inspect both `Survey::games` and `Survey::problems`. Each candidate
   retains its own app ID and library. Compare `Candidate::library()` with the canonical path of the library
   the player selected. One Steam client directory may lead to records in several libraries.
4. On Windows, `records::Records::system` reads Epic and KRLauncher files. The explicit directory methods
   support relocated folders. Pass the publisher and title key to `records::hoyoplay` and validate a returned
   path with `Game::at`. Multiple records may refer to the same canonical folder.

## Choose a route

The installation describes files. A target adds the execution environment. A route selects the program
responsible for starting the game. Keeping these choices separate lets an externally managed game remain
observable without inventing a launch command. A caller can use `Snapshot` on its own.

`Launch::windows` takes the installation directly. `Launch::umu` also takes a prefix and runner.
`Candidate::launch` binds a Steam manifest to a native Windows target or its default Proton prefix.
`Launch::new` accepts a separate `Target` and `Route` when the caller already stores those choices.
Prelude refuses mismatches during preparation. An external route supports observation only.
For an independent program with a documented command format, use [a launcher adapter](INTEGRATIONS.md).
The adapter is responsible for connecting the program's arguments to the selected target.

Call `prepare` to examine the command. It performs file and route validation. Spawning that command
yourself bypasses the activity checks, session tracking and consent handling in `start`.

## Interpret the evidence

| Observation | Result |
| --- | --- |
| Any configured image is visible | `Running`, possibly a wrapper or another installation |
| Observation incomplete and no match visible | `Unknown` |
| No match in a successful scan, directly owned Windows client | `Running` until the handle signals exit, then `Idle`. A handle query failure gives `Unknown`. |
| No match, dispatcher still active, client never seen | `Starting` |
| No match, dispatcher exited, client never seen | `Unknown` |
| No match in a successful scan after the client was seen | `Idle` |
| Successful plain snapshot with no match or session context | `Idle` |

A successful direct Windows start gives Prelude a handle to the client, even when it exits between scans.
For wrappers, Steam, UMU and Windows shell starts, Prelude tracks whether the client has ever appeared by
name. Seeing only a separate starter cannot establish handoff. If `Play.exe` starts `bin/Play.exe`, both
names count as activity but neither proves which file ran. After the wrapper exits, an empty scan stays
`Unknown`. Use a single executable description only when the game really starts directly.

Matching uses lowercased image names. Concurrent installations and multiple prefixes can be
indistinguishable. A dispatcher ID identifies the child started by Prelude.
`dispatcher_exit` polls it. `wait_dispatcher` blocks until it exits. Neither proves game completion.

Keep the receipt until the request is resolved. Dropping it leaves the child alone. On Unix an early drop
attempts to start one waiting thread to reap a still-running dispatcher. Normal polling or waiting reaps it
without a thread. If the OS cannot create a thread, the child may remain unreaped until its parent exits.
After explicit user confirmation, `terminate_client` can forcibly end a direct Windows
client by its owned handle. All other shutdown belongs to the game or launcher.

## Resume observation after a restart

`Handoff` is the same decision logic used by `Session::observe`. It records one fact per dispatch,
whether a scan has ever seen the distinct client name. Give it the same game and fresh snapshot each
time. Save `seen_client()` with the dispatch ID. Restore it only for that dispatch. A launcher's exit,
a timeout or the starter's name alone cannot set this flag.

A durable owner should use `Handoff::observe_session` while it has a live Prelude session, then
`Handoff::observe` after a restart or if another program dispatched the game. The former polls the
dispatcher and can use a direct Windows client handle. The latter uses only visible processes and
saved evidence. A handle cannot be reconstructed from a PID. Choose one history for the entire
operation. `Session::observe` tracks its own history for standalone applications. Calling it separately
cannot add evidence to a durable owner's handoff.

Use `Launch::target` to check the selected installation and prefix, then `Launch::bind` to associate
a fresh caller-assigned ID with a single attempt. The caller retains the ID for recovery. The bound
request is consumed by `start`. Only a successful session returns the ID via `Session::binding`.
Check `Session::target` against the original selection before accepting evidence. The ID is a correlation label. Prelude has no authority to validate or revoke it. Keep it private,
start immediately, and destroy outstanding requests before abandoning an operation.

## What stays in the caller

Serialize competing requests and persist pending state if several processes can initiate Play. Decide how
to present ambiguity, reconcile launches across restarts and handle sandbox visibility. Discovery and process
observation are synchronous. Run filesystem work off the UI thread. Changes to game files, deployment, IPC,
configuration and logs belong to the embedding application.

One library keeps the target and session rules shared. The platform modules own OS details. Add a new route
when it has distinct validation and lifecycle rules. An external launcher that already handles startup can
keep using process observation without any new dependency.
