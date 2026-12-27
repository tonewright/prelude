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

fn capture() -> Snapshot {
    let list = Snapshot::capture();
    assert!(list.problem().is_none(), "{:?}", list.problem());
    list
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
    let check = || {
        for source in [&all, &one] {
            let survey = source.discover(&game);
            assert!(survey.problems().is_empty(), "{:?}", survey.problems());
            assert_eq!(survey.games().len(), 1);
            assert_eq!(survey.games()[0].app_id().get(), 256);
        }
    };
    check();
    let list = Snapshot::from_names((0..500).map(|id| format!("Task{id}.exe")));
    let n = if cfg!(debug_assertions) { 1 } else { 20 };
    measure("idle check over 500 names", 50000 * n, || list.activity(black_box(&game)));
    measure("native process snapshot", n * 5, capture);
    measure("Steam with an app ID", n * 10, || one.discover(&game));
    measure("Steam over 256 manifests", n, || all.discover(&game));

    let folder = apps.join("common/Title256");
    fs::create_dir(folder.join("bin"))?;
    fs::write(folder.join("bin/Client.exe"), "")?;
    let pair = Game::new("App.exe", "bin/Client.exe")?;
    let survey = one.discover(&pair);
    let candidate = &survey.games()[0];
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::fs::symlink;
        let prefix = candidate.prefix_path();
        fs::create_dir_all(prefix.join("drive_c"))?;
        fs::create_dir(prefix.join("dosdevices"))?;
        symlink("../drive_c", prefix.join("dosdevices/c:"))?;
        symlink(&folder, prefix.join("dosdevices/g:"))?;
    }
    let program = root.join("steam.exe");
    fs::write(&program, "")?;
    let request = candidate.launch(program)?;
    measure("Steam prepare, starter and client", n * 10, || request.prepare().unwrap());

    let client = Game::single("Client.exe")?;
    let nested = one.clone().with_search(prelude_launch::Search::OneLevel);
    assert!(nested.discover(&client).games()[0].is_nested());
    measure("Steam ID, one-level lookup", n * 10, || nested.discover(&client));

    let mut ids = String::new();
    for id in 1..=256 {
        fs::create_dir_all(apps.join(format!("common/Title{id}")))?;
        ids.push_str(&format!(r#""{id}" "1" "#));
    }
    let path = root.display().to_string().replace('\\', "\\\\").replace('"', "\\\"");
    let libraries = format!(r#""libraryfolders" {{ "0" {{ "path" "{path}" "apps" {{ {ids} }} }} }}"#);
    fs::write(apps.join("libraryfolders.vdf"), libraries)?;
    check();
    measure("Steam ID with libraryfolders.vdf", n * 10, || one.discover(&game));
    measure("Steam over 256 installed folders", n, || all.discover(&game));
    fs::remove_dir_all(root)
}
