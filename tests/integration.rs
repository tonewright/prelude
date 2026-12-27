// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Public API and platform behavior.

#[path = "cases/discovery.rs"]
mod discovery;
#[path = "cases/external.rs"]
mod external;
#[path = "cases/lifecycle.rs"]
mod lifecycle;
#[cfg(target_os = "linux")]
#[path = "cases/proton.rs"]
mod proton;
#[cfg(windows)]
#[path = "cases/native.rs"]
mod native;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("case-{}-{id}", std::process::id()));
        fs::create_dir_all(root.parent().unwrap()).unwrap();
        fs::create_dir(&root).unwrap();
        Self(root)
    }

    fn file(&self, path: &str, data: &str) -> PathBuf {
        let path = self.0.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, data).unwrap();
        path
    }

    fn steam(&self, id: u32) -> prelude_launch::Candidate {
        self.file("steamapps/common/Play/Test Prelude.exe", "");
        self.file(&format!("steamapps/appmanifest_{id}.acf"),
            &format!(r#""AppState" {{ "appid" "{id}" "installdir" "Play" }}"#));
        let game = prelude_launch::Game::new("Test Prelude.exe", "Test Prelude.exe").unwrap();
        prelude_launch::Steam::roots([&self.0]).with_app(id.try_into().unwrap()).discover(&game).games()[0].clone()
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}
