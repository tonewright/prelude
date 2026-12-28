# Platform support

Windows and Linux x64 tests use local programs and simulated launchers.

## Windows

Direct launches start the wrapper in the game root or an explicitly selected client in its own
directory. Use `arg` for literal arguments or `windows_raw` for a trusted command tail. They are
mutually exclusive. Direct launch removes `__COMPAT_LAYER` from the child environment only.
`roaming()` follows the current user's redirected application data folder.
Prelude reads registry paths into a buffer of 32,768 UTF-16 code units including the terminating NUL.

Error 740 returns `LaunchError::ElevationRequired`. On trusted direct launches, `windows_consent()`
lets the shell ask for consent after that error. The shell inherits the caller's environment and
offers no forced stop.

| Result | What to do |
| --- | --- |
| `Declined` | The user cancelled. Stop. |
| `Unconfirmed` | The shell accepted the request without a usable process identity. Check what started before retrying. |

On Windows x64, Prelude tries [basic process information](https://learn.microsoft.com/en-us/windows/win32/api/winternl/nf-winternl-ntquerysysteminformation)
when available (Windows 11 build 26100.4770 onward). Missing exports, rejected requests and invalid
results fall back to Tool Help. Prelude remembers an unsupported class for the process lifetime.
Both collectors require the caller's image in a complete scan. See [benchmarks](COST.md).

## Steam

Prelude reads quoted UTF-8 KeyValues from `steamapps/libraryfolders.vdf` and `appmanifest_ID.acf`.
It accepts legacy paths and modern library objects. Limits per file are 2 MiB, 65,536 fields and
32 levels below the root. A stale manifest for an explicitly requested ID appears in `problems()`.

`-applaunch ID` leaves entry selection and launch options to Steam. Choose the client managing the
selected library. Prelude checks the manifest, installation and, on Linux, the
[default prefix](https://github.com/ValveSoftware/Proton/wiki/Proton-FAQ#how-does-proton-manage-wine-prefixes)
at `steamapps/compatdata/ID/pfx`. If missing, start the game once through Steam.
Use external startup when overrides or sandbox mappings give Steam a different view.

## Linux and Proton

- `Prefix::open` requires an existing prefix with `dosdevices/c:` pointing to `drive_c`.
  Reopen it after changing mappings. Supply the guest user explicitly.
- `LaunchTarget::validate()` and `Launch::prepare()` recheck the selected prefix and require
  guest mappings for both the starter and the client. A single executable is checked once.
- `guest` picks the most specific mapped directory, then the lowest drive letter on ties.
  `host` resolves the reverse path. Both require existing paths with exact host case.
  Never assume a `Z:` drive.
- [UMU](INTEGRATIONS.md#use-a-different-proton-build) receives a host executable path and separate
  arguments. The runner controls downloads and prefix changes.
- Process scans read visible entries for the current user under `/proc`. Prelude checks `comm`,
  the first argument's executable name and the guest argument for `wine`, `wine64` and their preloaders.
  Prelude reads up to 256 bytes of `comm` and 32 KiB of `cmdline`. A matching `comm` keeps the game
  busy. Only a full executable argument can confirm a client.
  If a runner exposes the client solely through `comm`, an empty scan after exit leaves the
  handoff unresolved. Empty command lines are skipped. Non-UTF-8 names cannot match.
  If the command line limit cuts off a required argument, the scan is incomplete.
  Sandboxes and renamed clients can hide a game.

## What the tests cover

Windows tests use copied programs to check directories, arguments, child environment, shell launch,
handles, process scans and direct termination. They also check launcher records and Steam arguments.
Ubuntu under WSL uses real drive links, argument recorders for Steam and UMU, and a native process
with a Windows-style image path.

Run `cargo test --locked --test integration external` for the
[external observation fixtures](../tests/cases/external.rs). A supervisor starts the test
program under different names using copies on Windows and hard links on Linux.
It holds each process open with a pipe until the test observes it.
After exit the fixture checks for a complete scan without the image. Windows can still
list a process after its handle signals exit.
The tests cover wrapper exit, a gap before a late client, failed scans, restored observation
and a single executable. On Linux the wrapper's shortened name matches the client's name.
The [Steam fixture](../tests/cases/proton.rs) checks two app IDs and two disposable
prefixes for the same installation, including a swapped prefix and a changed mapping.
It prepares commands without starting Steam or Proton.

## Before claiming live compatibility

- On **Windows**, check wrapper and direct starts, working directories, literal arguments, consent,
  cancellation, closure and the parent environment.
- With **Steam**, try a secondary library on each OS. Check delayed startup, restart and external launches.
  On Linux verify the prefix and Proton build inside the game.
- With **UMU**, try a non-default prefix and paths with spaces. Verify guest paths and refusal on a
  missing mapping.

Record OS, runner versions, route and outcome. Omit player paths, tokens and raw commands.
