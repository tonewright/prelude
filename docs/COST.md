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
| Idle lookup on 500 cached image names | 15 ns | 18 ns |
| Collect one live process snapshot | 357 µs | 307 µs |
| One known Steam ID, sparse library | 642 µs | 15 µs |
| All 256 manifests, sparse library | 55.8 ms | 2.83 ms |
| One known Steam ID, full library | 964 µs | 67 µs |
| All 256 manifests, full library | 86.6 ms | 3.93 ms |

The hosts have different process populations and filesystems, so use these figures only as local baselines.
Capture once per refresh. Reuse the result across games. A launch
does two fresh checks around preparation to narrow the race with external launchers. Never run discovery
on every process poll.

An ID filter probes the named manifests in each known library. With no filter, discovery enumerates each
library once. A snapshot owns a sorted set of lowercased names. It does no filesystem or OS work during
lookup. Tests assert results only. Compare performance changes on the same host with the same workload.

## Compare Windows collectors

Run `cargo test --locked --release --lib compare_collectors -- --ignored --nocapture` on a supported
Windows x64 host. The comparison warms both implementations, alternates their order for 50 pairs and
checks the caller's image in each result. A missing basic-information class fails this diagnostic.
The normal API falls back automatically.

| Direct call on Windows build 26300 | Median | p95 |
| --- | ---: | ---: |
| Tool Help | 25.025 ms | 26.584 ms |
| Basic process information | 0.619 ms | 0.733 ms |

The separate public survey averaged 27.18 ms before the change and 0.357 ms after, over 100 calls per run.
The paired comparison is the better estimate of the collector change. No process names are cached across
captures. Older Windows versions retain the Tool Help cost.
