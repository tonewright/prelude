# Platform coverage

**Status:** partly built, 2026-12-25. Local evidence and the remaining acceptance checks for Windows and Linux x64.

## Windows

Direct launch uses the game root for the starter and the executable directory for an explicit client.
`arg` supplies literal arguments. `windows_raw` accepts a trusted command tail and excludes `arg`.
Direct launch removes `__COMPAT_LAYER` from the child environment. The parent stays unchanged.
`roaming()` resolves the current user's redirected roaming application data folder.

By default error 740 returns `LaunchError::ElevationRequired`. On a trusted direct request, `windows_consent()`
allows the shell to present normal OS consent after that error. The shell uses the caller's environment.
`Declined` means the prompt was cancelled. `Unconfirmed` means the shell accepted the request without
returning a usable process identity. Reconcile before trying again. The shell path has no forced stop.

On Windows x64, Prelude tries [basic process information](https://learn.microsoft.com/en-us/windows/win32/api/winternl/nf-winternl-ntquerysysteminformation)
through a dynamically resolved function. Windows 11 build 26100.4770 introduced this class. An unsupported
class is remembered for the process lifetime. Missing exports, rejected requests and invalid results use
Tool Help. Neither collector accepts a scan missing the caller. A failed fallback leaves activity unknown
unless it already observed a match. See the [direct comparison](COST.md).

The Windows tests start copies of a test program, inspect the process list, stop a direct child
and wait on a normal shell launch. They check a nested client's working directory, literal arguments,
the child environment, process handles, JSON records and Steam arguments. The ignored tests include a child fixture and the optional direct comparison.

## Steam

Prelude reads quoted UTF-8 KeyValues records from `steamapps/libraryfolders.vdf` and `appmanifest_ID.acf`.
It accepts legacy library paths and modern library objects. Files are limited to 2 MiB. KeyValues parsing
allows 65,536 fields and 32 nested levels below the root. Missing titles and unrelated games are expected.
An explicit ID surfaces a stale matching manifest as a problem.

Dispatch uses `-applaunch ID`. Steam owns launch options and entry selection. Prelude checks the manifest,
installation and, on Linux, [per-title prefix](https://github.com/ValveSoftware/Proton/wiki/Proton-FAQ#how-does-proton-manage-wine-prefixes)
at `steamapps/compatdata/ID/pfx`. Start the game once through Steam if the prefix does not exist.
The selected Steam client must actually manage that library. Overrides and sandbox path remapping are
outside the manifest. Use an external route if the client and caller do not share the expected view.

## Linux and Proton

`Prefix::open` reads an existing prefix. `dosdevices/c:` must resolve to `drive_c`. Host-to-guest conversion
takes the most specific mapped directory and the lowest drive letter on ties. Both directions require
existing paths and exact host case. `Prefix::roaming` and `Prefix::local` require the guest user explicitly. Neither `Z:`
nor any user name is assumed. Reopen the prefix after changing mappings.

For a non-Steam title supply an absolute [UMU](https://github.com/Open-Wine-Components/umu-launcher)
program, a distribution containing `proton` and a prefix. Prelude passes the host executable path and
individual arguments, sets `WINEPREFIX` and `PROTONPATH`, and sets or clears `GAMEID` and `STORE`.
The selected launcher controls runtime downloads and any changes it makes to the prefix.
See [integrations](INTEGRATIONS.md) for per-launch settings or independent launcher commands.

Linux observation checks visible same-owner entries under `/proc`. It reads `comm` and the executable
name in the first argument, plus the guest argument for `wine`, `wine64` and their preloaders. It skips
empty command lines. A non-UTF-8 name cannot match the configured Unicode image names. A required
argument cut off at 32 KiB makes the scan incomplete. Restricted process views, custom launchers,
changed names and hidden clients can prevent detection.

Ubuntu tests run native Rust under WSL. They create real symlinks, simulate Steam and UMU with argument
recorders, and observe a live Linux process with a Windows-style image path. They do not run Wine or a game.

## Before claiming live compatibility

- On Windows, start a trusted title through its wrapper and direct client. Check working directories, literal
  arguments, required consent, cancellation and closure. Confirm the parent environment stays unchanged.
- With Steam on each host, use a secondary library. On Linux verify the selected prefix and Proton version
  inside the running title. Check a delayed handoff, restart and external start.
- With UMU, use an existing non-default prefix and a path containing spaces. Confirm the game sees the same
  folder via the mapped drive. Repeat with a missing mapping and verify refusal before dispatch.
- Record OS, runner versions, route and outcome. Omit player paths, tokens and raw command lines.
