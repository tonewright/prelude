# Prelude documents and decisions

**Status:** built, 2026-12-25. Index of current behavior, design decisions and project records.

| Document | Subject |
| --- | --- |
| [Readme](README.md) | First launch and examples |
| [Boundaries](docs/BOUNDARIES.md) | Installation, environment, route and session ownership |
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
- Expose an explicit unknown state. A timeout cannot settle a delayed handoff. See
  [lifecycle](docs/BOUNDARIES.md).
