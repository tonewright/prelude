// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Measure work separately from fixture construction. Run with cargo bench --bench survey.

use prelude_launch::{Game, Snapshot, Steam};
use std::fs;
use std::hint::black_box;
use std::num::NonZeroU32;
use std::time::Instant;

fn measure<T>(label: &str, count: u32, mut operation: impl FnMut() -> T) {
    black_box(operation());
    let start = Instant::now();
    for _ in 0..count {
        black_box(operation());
    }
    println!("{label:36} {:?} per call ({count} iterations)", start.elapsed() / count);
}

fn main() -> std::io::Result<()> {
    let root = std::env::temp_dir().join(format!("prelude-bench-{}", std::process::id()));
    fs::create_dir(&root)?;
    let apps = root.join("steamapps");
    fs::create_dir_all(apps.join("common/Title256"))?;
    for id in 1..=256 {
        let path = apps.join(format!("appmanifest_{id}.acf"));
        fs::write(path, format!(r#""AppState" {{ "appid" "{id}" "installdir" "Title{id}" }}"#))?;
    }
    fs::write(apps.join("common/Title256/App.exe"), "")?;
    let game = Game::new("App.exe", "App.exe")?;
    let all = Steam::roots([&root]);
    let one = all.clone().with_app(NonZeroU32::new(256).unwrap());
    assert_eq!(all.discover(&game).games().len(), 1);
    assert_eq!(one.discover(&game).games().len(), 1);
    let list = Snapshot::from_names((0..500).map(|id| format!("Task{id}.exe")));
    let n = if cfg!(debug_assertions) { 1 } else { 20 };
    measure("idle check over 500 names", 50000 * n, || list.activity(black_box(&game)));
    measure("native process snapshot", n * 5, Snapshot::capture);
    measure("Steam with an app ID", n * 10, || one.discover(&game));
    measure("Steam over 256 manifests", n, || all.discover(&game));
    fs::remove_dir_all(root)
}
