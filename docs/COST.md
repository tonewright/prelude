# Discovery and process benchmarks

**Capture one snapshot per refresh.** Reuse it across games. A lookup checks lowercased names
in memory. `start()` takes fresh snapshots before and after preparation.

**Search by Steam app ID when possible.** An ID filter checks specific manifests in each library.
Without one, Prelude enumerates each library. Run discovery separately from process polling.

## Reproduce the measurements

Run `cargo bench --locked --bench survey`. The [benchmark](../benches/survey.rs) creates 256
manifests with one match. The sparse library contains only the matching installation. The full
library has all 256 folders and a modern `libraryfolders.vdf` app index. The benchmark checks
results and warms each operation once. Averages exclude setup and cleanup.

## Before and after the discovery and launch changes

These are medians of six paired runs with Rust 1.95 on Windows x64 and Ubuntu x64 under WSL.
Each cell shows `d9ef142` → `1fb3df8`. The WSL fixtures used the Linux filesystem.
Compare revisions within each column. Process counts and filesystems differ between hosts.

| Operation | Windows | WSL |
| --- | ---: | ---: |
| Idle lookup on 500 cached names | 14 → 17 ns | 8 → 10 ns |
| Collect one live process snapshot | 327 → 311 µs | 76.0 → 78.6 µs |
| Known Steam ID, sparse library | 246 → 237 µs | 8.62 → 8.42 µs |
| All 256 manifests, sparse library | 18.75 → 19.39 ms | 1.15 → 1.19 ms |
| Prepare Steam request for a starter and client | 269 → 271 µs | 34.0 → 32.5 µs |
| Known Steam ID, full library | 382 → 376 µs | 29.24 → 29.21 µs |
| All 256 manifests, full library | 31.78 → 31.60 ms | 1.93 → 1.80 ms |
| Known Steam ID, one-level search (new) | 346 µs | 15.3 µs |

The sparse scan took about 3% longer on both systems. Filtering by ID avoided most of
that work. The one-level case checks a missing root executable and one matching child.

To repeat the comparison, use [the same harness](../benches/survey.rs) for both builds.
For `d9ef142`, omit the four lines from `let client = Game::single("Client.exe")?;` through
the one-level measurement. Build each revision once with
`cargo bench --locked --bench survey --no-run`. Run both executables six times each,
alternating which goes first in each pair.
Take the median of the per-call averages for each operation.

## Compare Windows collectors

```sh
cargo test --locked --release --lib compare_collectors -- --ignored --nocapture
```

This diagnostic requires basic process information. It warms both collectors, alternates their
order for 50 pairs and checks that each result includes the caller. The public API falls back to
Tool Help on older systems.

| Direct call on Windows build 26300 | Median | p95 |
| --- | ---: | ---: |
| Tool Help | 18.501 ms | 20.147 ms |
| Basic process information | 0.270 ms | 0.445 ms |
