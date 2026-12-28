# Prelude documentation

| Document | Subject |
| --- | --- |
| [Readme](README.md) | Add the library, find game files and track a launch |
| [Boundaries](docs/BOUNDARIES.md) | Guarded discovery, route review and session identity |
| [Integrations](docs/INTEGRATIONS.md) | Launch from an existing manager or add a new launcher command |
| [Compatibility](docs/COMPATIBILITY.md) | Platform contracts, process fixtures and acceptance checks |
| [Cost](docs/COST.md) | Windows and WSL benchmarks for discovery, preparation and observation |
| [Security](SECURITY.md) | Trusted input and reporting |
| [Changes](CHANGELOG.md) | Release notes and migration from earlier Git revisions |
| [Contributing](CONTRIBUTING.md) | Verification and commits |
| [Repository guide](CLAUDE.md) | Rules for changes |
| [Agent entry](AGENTS.md) | Repository guide and numeric literals |

## Design decisions

- One crate shares launch and observation rules across platforms. Linux uses the standard library.
  Windows also uses `windows-sys`, `serde_json` and its `serde_core` visitor API.
- `Game` describes the expected paths. `GameFiles` records a match. `LaunchTarget` pairs
  those files with Windows or a Proton prefix. Each route builds a command
  and the platform dispatcher owns the child. `Session` ties it to a target and an attempt.
- Applications own title IDs, settings, deployment and IPC. Keeping the catalog outside Prelude
  lets publishers change game layouts without requiring a library release.
- [One-level discovery](docs/BOUNDARIES.md#search-one-level-below-a-store-record) is
  opt-in for Steam and Epic. A nested match cannot authorize an app-ID-only launch.
- Use installed Steam and UMU runners. Custom command adapters live in the caller, so they can
  change independently. Observation also works without a launch command.
- A direct Windows handle can catch a short-lived client. A wrapper's exit alone leaves the launch
  unresolved. Linux thread labels can block a start, but only full image names can confirm
  a sighting. Live and restored sessions use the [same rules](docs/BOUNDARIES.md).
- Prefer basic process information on Windows x64 and keep Tool Help for compatibility.
  Share snapshots within one refresh. Recheck before starting a game.
