# Changelog

## 0.1.0 · 2026-12-27

### Upgrading from earlier Git revisions

- Rename `Install` to `GameFiles` and `Target` to `LaunchTarget`. Update imports,
  type annotations and constructor paths. The `install()` and `target()` accessors
  and the Windows record field `install` keep their names.

### Discovery and launch

- Transfer client sightings from a live session with `Session::handoff()`.
- Add opt-in one-level discovery for Steam and Epic. Nested Steam matches support
  inspection only. Exact store lookups remain the default.
- Support read guards for exact folders and Windows records. Reject duplicate installation
  fields and incomplete Proton mappings.
- Keep Linux thread names as busy signals. A truncated or renamed wrapper thread can
  no longer confirm a client sighting on its own.
- Carry a private attempt tag separately from a session's recovery ID.
- Hold a caller's read lease during Steam and folder discovery. Inspect the requested route,
  entry, consent and game arguments before dispatch.
- The discovery and play examples check for an idle game before inspecting files.
- Discover games in selected folders, Steam libraries and Windows launcher records.
  `Game::single` and `Candidate::library` simplify selection. Discovery skips unrelated files.
- Start games with `Launch::windows`, Steam, `Launch::umu` or a [custom launcher](examples/integration.rs)
  through `Launch::via`. UMU and custom launchers accept child environment changes.
- Resolve existing Proton drive mappings and the selected user's roaming and local data folders.
- Recheck files before launch. The [play example](examples/play.rs) supports read-only `--check`
  and interactive process observation.
- Track direct Windows clients by handle. Use the faster process collector on recent Windows x64
  builds with Tool Help as a fallback. Handle non-UTF-8 names and truncated Linux command lines.
- Check names without reading a game folder. Bind a launch ID to a selected target and resume
  external observation with `Handoff`. Ambiguous wrapper exits remain unresolved.
