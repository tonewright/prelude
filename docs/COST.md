# Cost of discovery and observation

**Status:** built, 2026-12-25. Reproducible benchmarks and guidance for callers.

Run `cargo bench --locked --bench survey`. The [benchmark](../benches/survey.rs) generates one library
with 256 app manifests and one matching folder. The first pair of Steam measurements uses a sparse
library with just the matching folder on disk. The second pair includes all 256 installation folders
and a modern `libraryfolders.vdf` with the app index. The benchmark checks the survey results, rejects
failed process scans and warms each operation once. Fixture creation and cleanup are outside the measurements.
The table gives local release-build averages, rounded for comparison.

| Operation | Windows x64 | Ubuntu x64 under WSL |
| --- | ---: | ---: |
| Idle lookup on 500 cached image names | 17 ns | 21 ns |
| Collect one live process snapshot | 25.7 ms | 156 µs |
| One known Steam ID, sparse library | 654 µs | 12 µs |
| All 256 manifests, sparse library | 56.6 ms | 3.12 ms |
| One known Steam ID, full library | 974 µs | 64 µs |
| All 256 manifests, full library | 92.2 ms | 5.06 ms |

The hosts have different process populations and filesystems, so use these figures only as local baselines.
Capture once per refresh. Reuse the result across games. A launch
does two fresh checks around preparation to narrow the race with external launchers. Never run discovery
on every process poll.

An ID filter probes the named manifests in each known library. With no filter, discovery enumerates each
library once. A snapshot owns a sorted set of lowercased names. It does no filesystem or OS work during
lookup. Tests assert results only. Compare performance changes on the same host with the same workload.
