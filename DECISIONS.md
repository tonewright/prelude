# Prelude documents and decisions

**Status:** built, 2026-12-25. Index of current behavior, design decisions and project records.

| Document | Subject |
| --- | --- |
| [Readme](README.md) | Read-only discovery, startup and watching a session |
| [Boundaries](docs/BOUNDARIES.md) | Installation, environment, route and session ownership |
| [Integrations](docs/INTEGRATIONS.md) | Launch from an existing manager or add a new launcher command |
| [Compatibility](docs/COMPATIBILITY.md) | Platform contracts and acceptance checks |
| [Cost](docs/COST.md) | Measuring discovery and observation |
| [Security](SECURITY.md) | Trusted input and reporting |
| [Changes](CHANGELOG.md) | Release record |
| [Contributing](CONTRIBUTING.md) | Verification and commits |
| [Repository guide](CLAUDE.md) | Rules for changes |
| [Agent entry](AGENTS.md) | Guide pointer |

## Decisions

- Keep one crate with platform modules. Separate packages would version the same launch and observation
  rules independently before a second consumer needs either half on its own.
- Accept launcher identity and installation data from the caller. A built-in game catalog would couple
  releases to publisher updates. External managers can own startup without an adapter.
- Use installed Steam and UMU runners. Prelude does not maintain a private Proton invocation or install
  toolchains. See [platform coverage](docs/COMPATIBILITY.md).
- Give independent launchers a checked program and literal arguments. A launcher-specific adapter can
  live in the consumer without a plugin ABI, new dependency or release of Prelude. Keep observation
  separate so inspecting an externally managed game cannot start a second copy.
- Use a direct Windows client handle to track its lifetime. A process scan can miss a short-lived client.
  A wrapper's handle or a shared basename cannot identify its child, so an unresolved handoff stays
  unknown. See [lifecycle](docs/BOUNDARIES.md).
- Prefer the basic process list on Windows x64. Keep Tool Help for compatibility and retry transient failures.
  Share snapshots within one refresh, never across authorization checks. See [cost](docs/COST.md).
- Share handoff rules between live sessions and external dispatchers. Persist only the client observation
  in the caller's store. A bound start carries its caller's ID without putting it into the child command.
