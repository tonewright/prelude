# Security

**Status:** built, 2026-12-25. Trust requirements for launchers using Prelude.

## Before launch

- Let the user select trusted installations, programs and prefixes. Treat store records as hints.
  A canonical path identifies a location. Anyone with write access could replace the executable.
- Keep adapters in trusted code. Verify that each profile selects the intended game. Never take
  arbitrary commands, paths or environment settings from remote messages or untrusted profiles.
- Pass arguments separately and validate them against the receiving program's rules. Reserve raw
  Windows command tails for trusted input. Inspect the installation before enabling consent.
- Keep secrets out of command lines. Prepared commands can expose arguments and environment
  values in debug output. Never log them.

## While tracking a game

Process names cover only what the caller can see. Check visibility and coordinate file access
in the application. An idle scan alone cannot authorize a write. If a launch might have succeeded,
resolve it before retrying.

## Report a vulnerability

Use the repository host's private reporting channel or ask the maintainer for a private contact.
Include the revision, platform and a minimal example without personal paths or credentials.
