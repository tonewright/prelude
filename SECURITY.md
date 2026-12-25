# Security

**Status:** built, 2026-12-25. Trust requirements and handling suspected vulnerabilities.

Treat store metadata as a hint. Require an explicit selection of trusted roots, programs, prefixes and
arguments. Inspect the installation before opting into Windows consent. A canonical path establishes
location only. It cannot authenticate an executable or prevent another process replacing it. Keep
untrusted users from modifying the selected directories.

Use individual arguments for untrusted text and apply the receiving program's own argument policy.
Reserve raw Windows tails for trusted input. Avoid secrets in command lines and diagnostics.
Prelude never passes a shell command string to a command interpreter.

A custom launcher adapter controls the executable, working directory, arguments and child environment.
Keep that code in the trusted application. Never accept arbitrary program paths, arguments or environment
maps from store metadata, remote messages or untrusted profiles. Validate the selected game association.
Do not log a prepared command. Its debug output may include arguments and environment values.

Process names are observations in the caller's visible namespace. An idle observation cannot authorize a
file change on its own. Serialize sensitive operations in the caller and handle incomplete visibility
explicitly. Never treat a dispatch error with an unconfirmed outcome as permission to retry automatically.

Report a suspected vulnerability privately to the maintainer through the repository host's private
reporting channel when available. Otherwise request a private contact before sending details. Include
the revision, platform and a minimal synthetic example. Leave personal paths and credentials out.
