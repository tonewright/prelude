// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::Folder;
use prelude_launch::{Activity, Game, Launch, LaunchError, LaunchTarget, Route, Snapshot};
use std::io;

#[test]
fn active_and_unknown_are_distinct_from_idle() {
    let game = Game::new("Start.exe", "bin/CLIENT.exe").unwrap().with_image("Other.exe").unwrap();
    let list = Snapshot::from_names(["client.EXE"]);
    assert_eq!(list.activity(&game), Activity::Running);
    assert_eq!(list.activity_for_names(&["Start.exe", "CLIENT.exe"]), Activity::Running);
    assert_eq!(list.activity_for_names(&["Start.exe"]), Activity::Idle);
    assert_eq!(Snapshot::from_names(["other.exe"]).activity(&game), Activity::Running);
    assert_eq!(Snapshot::from_names(["unrelated.exe"]).activity(&game), Activity::Idle);
    let failed = Snapshot::failed(io::Error::other("offline"));
    assert_eq!(failed.activity(&game), Activity::Unknown);
    assert_eq!(failed.activity_for_names(&["client.exe"]), Activity::Unknown);
    assert!(failed.problem().is_some());
}

#[test]
fn external_targets_remain_observable_without_a_spawn_fallback() {
    let dir = Folder::new();
    let candidate = dir.steam(1);
    let req = Launch::new(LaunchTarget::windows(candidate.install().clone()), Route::External);
    assert!(matches!(req.prepare(), Err(LaunchError::Unsupported(_))));
}

#[test]
fn cannot_issue_a_steam_request_for_a_different_installation() {
    let one = Folder::new();
    let two = Folder::new();
    let candidate = one.steam(8);
    let other = two.steam(9);
    let program = one.file("Steam.exe", "");
    #[cfg(windows)]
    let target = LaunchTarget::windows(other.install().clone());
    #[cfg(target_os = "linux")]
    let target = LaunchTarget::proton(other.install().clone(), super::proton::prefix(&two, "pfx"));
    let req = Launch::new(target, Route::Steam { program, candidate });
    assert!(matches!(req.prepare(), Err(LaunchError::Invalid(_))));
}
