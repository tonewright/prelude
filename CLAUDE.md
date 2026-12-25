# Working on Prelude

**Status:** built, 2026-12-25. Repository guide for contributors and agents.

Read [ownership and sessions](docs/BOUNDARIES.md) and [contributing](CONTRIBUTING.md) first.

- Keep one public library and one implementation per task. Discovery is read-only.
  Callers own games, deployment, settings and IPC.
- Hand-format code. Limit files to 500 lines including tests. Use specific names instead of
  `util`, `common`, `helpers` or `misc`.
- Document public behavior in one or two lines. Reserve internal comments for hazards.
  Keep OS calls in platform modules and explain each unsafe block where it appears.
- Add a test for each regression. Use disposable fixtures, real platform calls when available
  and controlled launchers otherwise. Never assert wall time or commit run output, machine paths
  or player data.
- Update the relevant guide and [index](DECISIONS.md). Use plain English. Distinguish plans,
  partial support and verified behavior.
- Review substantial changes independently for code, architecture and performance.
  Report only completed checks and reviews. Get owner approval before pushing or publishing.
