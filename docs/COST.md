# Discovery and process benchmarks

**Status:** built, 2026-12-25. Local release builds on Windows x64 and Ubuntu x64 under WSL.

**Capture one snapshot per refresh.** Reuse it across games. A lookup checks a sorted list of
lowercased names in memory. `start()` takes fresh snapshots before and after preparation.

**Search by Steam app ID when possible.** An ID filter checks specific manifests in each library.
Without one, Prelude enumerates each library. Run discovery separately from process polling.

## Reproduce the measurements

Run `cargo bench --locked --bench survey`. The [benchmark](../benches/survey.rs) creates 256
manifests with one match. The sparse library contains only the matching installation. The full
library has all 256 folders and a modern `libraryfolders.vdf` app index. The benchmark checks
results and warms each operation once. Averages exclude setup and cleanup.

| Operation | Windows x64 | Ubuntu x64 under WSL |
| --- | ---: | ---: |
| Idle lookup on 500 cached image names | 15 ns | 18 ns |
| Collect one live process snapshot | 357 µs | 307 µs |
| One known Steam ID, sparse library | 642 µs | 15 µs |
| All 256 manifests, sparse library | 55.8 ms | 2.83 ms |
| One known Steam ID, full library | 964 µs | 67 µs |
| All 256 manifests, full library | 86.6 ms | 3.93 ms |

Compare runs on the same host. Filesystems and process counts differ between hosts.

## Compare Windows collectors

```sh
cargo test --locked --release --lib compare_collectors -- --ignored --nocapture
```

This diagnostic requires basic process information. It warms both collectors, alternates their
order for 50 pairs and checks that each result includes the caller. The public API falls back to
Tool Help on older systems.

| Direct call on Windows build 26300 | Median | p95 |
| --- | ---: | ---: |
| Tool Help | 25.025 ms | 26.584 ms |
| Basic process information | 0.619 ms | 0.733 ms |

The separate survey averaged 27.18 ms before the switch and 0.357 ms after, over 100 calls per
run. The paired test isolates the collector change more closely.
