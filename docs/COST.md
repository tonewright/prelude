# Cost of discovery and observation

**Status:** built, 2026-12-25. Reproducible benchmarks and guidance for callers.

Run `cargo bench --locked --bench survey`. The [benchmark](../benches/survey.rs) generates one library
with 256 app manifests and one matching folder. It warms each operation once. Fixture creation and cleanup
are outside the measurements. The table gives local release-build averages, rounded for comparison.

| Operation | Windows x64 | Ubuntu x64 under WSL |
| --- | ---: | ---: |
| Idle lookup on 500 cached image names | 19 ns | 20 ns |
| Collect one live process snapshot | 24.4 ms | 233 µs |
| Discover one known Steam ID | 850 µs | 24 µs |
| Discover across 256 manifests | 47.5 ms | 2.63 ms |

The hosts have different process populations and filesystems, so use these figures only as local baselines.
Capture once per refresh. Reuse the result across games. A launch
does two fresh checks around preparation to narrow the race with external launchers. Never run discovery
on every process poll.

An ID filter probes the named manifests in each known library. With no filter, discovery enumerates each
library once. A snapshot owns a sorted set of lowercased names. It does no filesystem or OS work during
lookup. Tests assert results only. Compare performance changes on the same host with the same workload.
