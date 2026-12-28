See [CLAUDE.md](CLAUDE.md) for the repository guide.

Keep obvious numbers inline. When a number encodes a limit, status code or layout
offset that a reader would have to look up, use a named constant. Prefer an existing
platform constant or derive the value from its source. For a one-off value, a short
comment explaining why it matters is enough. Apply the same rule in tests.
