# Working on Prelude

**Status:** built, 2026-12-25. Guide for changes to this repository.

Read [the boundary](docs/BOUNDARIES.md) and [contribution guide](CONTRIBUTING.md) first.

- Keep one public library. Games, deployment, settings and IPC belong to callers. Keep discovery read-only.
- Use the existing implementation for each subject. Keep files under 501 lines including tests.
  Avoid vague names such as `util`, `common`, `helpers` and `misc`. Hand-format code.
- Document public behavior in one or two lines. Reserve internal comments for hazards. Explain every unsafe
  block at its boundary. Keep OS calls in the platform modules.
- Each regression earns a case. Use disposable fixtures, real platform calls when available and controlled
  dispatchers for the rest. Never assert wall time. Keep run output, machine paths and player data out of Git.
- Update the relevant subject doc and [index](DECISIONS.md) with the change. Use short plain English.
  Mark design, partial coverage and verified behavior accurately.
- Review substantial changes independently for code, architecture and performance. Report only completed
  checks and reviews. Publishing and pushing require the owner's approval.
