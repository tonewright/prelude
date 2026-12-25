# Ownership and lifecycle

**Status:** built, 2026-12-25. Public types, their owners and the evidence each provides.

## Find the files

1. Build `Game` from trusted relative executable names. Use `with_image` for additional names that mean the
   installation is busy. The caller owns title IDs, arguments, rendering choices, settings and policies.
2. Use `Game::at` for a recorded folder. `Game::locate` also checks immediate child directories if the folder
   itself fails to match. Multiple matching children require an explicit choice.
3. `Steam::roots` takes one or more libraries or clients. `Steam::system` uses common existing locations.
   Supply `with_app` whenever possible. Inspect both `Survey::games` and `Survey::problems`. Each candidate
   retains its own app ID and library. Discovery never selects between competing records.
4. On Windows, `records::Records::system` reads Epic and KRLauncher files. The explicit directory methods
   support relocated folders. Pass the publisher and title key to `records::hoyoplay` and validate a returned
   path with `Game::at`. Multiple records may refer to the same canonical folder.

## Choose a route

The installation describes files. A target adds the execution environment. A route selects the program
responsible for starting the game. Keeping these choices separate lets an externally managed game remain
observable without inventing a launch command. A caller can use `Snapshot` on its own.

`Candidate::launch` binds the manifest to a native Windows target or its default Proton prefix. Direct and
UMU callers build a `Launch` with `Target::windows` or `Target::proton`. Call `prepare` to examine the exact
command. It performs file and route validation only. Spawning that command yourself bypasses the activity
checks, session tracking and consent handling in `start`.

## Interpret the evidence

| Observation | Result |
| --- | --- |
| Any configured image is visible | `Running`, possibly a wrapper or another installation |
| Observation incomplete and no match visible | `Unknown` |
| No match, dispatcher still active, client never seen | `Starting` |
| No match, dispatcher exited, client never seen | `Unknown` |
| No match in a successful scan after the client was seen | `Idle` |
| Successful plain snapshot with no match or session context | `Idle` |

A session tracks whether the **client** has ever appeared. Seeing only a separate starter cannot establish
that handoff. Matching uses lowercased image names. Identical basenames, concurrent installations and
multiple prefixes can be indistinguishable. A dispatcher ID identifies the child started by Prelude.
`dispatcher_exit` polls it. `wait_dispatcher` blocks until it exits. Neither proves game completion.

Keep the receipt until the request is resolved. Dropping it leaves the child alone. On Unix an early drop
attempts to start one waiting thread to reap a still-running dispatcher. Normal polling or waiting reaps it
without a thread. After explicit user confirmation, `terminate_client` can forcibly end a direct Windows
client by its owned handle. All other shutdown belongs to the game or launcher.

## What stays in the caller

Serialize competing requests and persist pending state if several processes can initiate Play. Decide how
to present ambiguity, reconcile launches across restarts and handle sandbox visibility. Discovery and process
observation are synchronous. Run filesystem work off the UI thread. Changes to game files, deployment, IPC,
configuration and logs belong to the embedding application.

One library keeps the target and session rules shared. The platform modules own OS details. Add a new route
when it has distinct validation and lifecycle rules. An external launcher that already handles startup can
keep using process observation without any new dependency.
