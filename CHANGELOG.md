# Changelog

**Status:** record, 2026-12-25. User-visible changes by release.

## Unreleased

- Speed up process observation on recent Windows x64 builds, retaining Tool Help as a fallback.

- Discover installations from manual selections, Steam libraries and Windows launcher records.
- Choose Windows direct, Steam, UMU or external startup. Resolve existing Proton drive mappings.
- Recheck files before launch and observe the handoff from launcher to client.
- Add `Game::single`, `Launch::windows`, `Launch::umu` and `Candidate::library`. Existing constructors still work.
- Track a direct Windows client by handle. Keep ambiguous wrapper handoffs unresolved.
- Continue discovery past unrelated files. Handle non-UTF-8 Linux process names and truncated command lines.
- Add a read-only `--check` mode and interactive process observation to the play example.
- Add `Launch::via` and an independent launcher example. Pass child variables to UMU or a custom launcher.
- Resolve the selected prefix user's local data and check a list of process names without accessing a game folder.
- Share client observation with external launchers through `Handoff` and resume it after restart.
- Bind a single launch attempt to an application dispatch ID and inspect the target before authorization.
