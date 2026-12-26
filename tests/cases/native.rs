// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::Folder;
use prelude_launch::{Activity, Game, Launch, Snapshot, records};
use std::fs;

#[test]
fn publisher_records_preserve_windows_paths_and_reject_relative_locations() {
    let dir = Folder::new();
    let epic = dir.file("demo.item", r#"{"InstallLocation":"D:\\Games\\A B"}"#);
    let kuro = dir.file("game.json", r#"{"path":"D:\\Games\\日本語"}"#);
    assert_eq!(records::epic(&epic).unwrap().to_str().unwrap(), r"D:\Games\A B");
    assert_eq!(records::kuro(&kuro).unwrap().to_str().unwrap(), r"D:\Games\日本語");
    let bad = dir.file("bad.json", r#"{"path":"..\\other"}"#);
    assert!(records::kuro(&bad).is_err());
    assert!(records::hoyoplay("publisher", r"bad\id").is_err());
}

#[test]
fn native_start_preserves_directory_and_detects_a_real_child() {
    let dir = Folder::new();
    let name = "bin/Prelude Test Client 42.exe";
    dir.file("Prelude Starter 42.exe", "");
    dir.file(name, "");
    fs::copy(std::env::current_exe().unwrap(), dir.0.join(name)).unwrap();
    let game = Game::new("Prelude Starter 42.exe", name).unwrap();
    let request = Launch::windows(game.at(&dir.0).unwrap())
        .entry(prelude_launch::Entry::Client)
        .arg("--ignored").arg("--exact").arg("native::child_process")
        .arg("--skip").arg("two words ü").bind_tagged("dispatch-id".into(), "attempt-only".into());
    assert_eq!(request.binding(), "dispatch-id");
    let mut session = request.start().unwrap();
    assert_eq!(session.binding(), Some("dispatch-id"));
    assert_eq!(session.binding_tag(), Some("attempt-only"));
    assert!(!format!("{session:?}").contains("attempt-only"));
    assert_eq!(session.target().install().root(), dir.0.canonicalize().unwrap());
    assert!(!format!("{session:?}").contains("dispatch-id"));
    assert!(session.wait_dispatcher().unwrap().success());
    assert!(session.dispatcher_exit().unwrap().unwrap().success());
    assert_eq!(fs::read_to_string(dir.0.join("bin/ready")).unwrap(), session.dispatcher_id().to_string());
    let empty = Snapshot::from_names(["Other.exe"]);
    assert_eq!(session.observe(&empty), Activity::Idle);
    let mut durable = prelude_launch::Handoff::new();
    assert_eq!(durable.observe_session(&mut session, &empty), Activity::Idle);
    assert!(!durable.seen_client());
}

#[test]
#[ignore = "entry point for the Windows child processes"]
fn child_process() {
    let exe = std::env::current_exe().unwrap();
    let name = exe.file_name().unwrap().to_str().unwrap();
    if name == "Prelude Owned Child 42.exe" {
        fs::File::open("parent.lock").unwrap().lock().unwrap();
        return;
    }
    if name != "Prelude Test Client 42.exe" {
        return;
    }
    let game = Game::new(name, name).unwrap();
    assert_eq!(Snapshot::capture().activity(&game), Activity::Running);
    assert_eq!(std::env::args().next_back().unwrap(), "two words ü");
    assert!(std::env::var_os("__COMPAT_LAYER").is_none());
    fs::write("ready", std::process::id().to_string()).unwrap();
}

#[test]
fn launcher_surveys_keep_provenance_and_continue_past_bad_files() {
    let dir = Folder::new();
    dir.file("parent/title/Game.exe", "");
    let epic = serde_json::json!({"InstallLocation": dir.0.join("parent/title")});
    let kuro = serde_json::json!({"path": dir.0.join("parent")});
    let good = dir.file("epic/Title.ITEM", &epic.to_string());
    let channel = dir.file("kuro/title/channel/kr_starter_game.json", &kuro.to_string());
    dir.file("epic/Invalid.item", "{");
    dir.file("epic/other.txt", "ignore");
    let game = Game::new("Game.exe", "Game.exe").unwrap();
    let mut result = records::Records::default();
    result.epic_in(&game, &dir.0.join("epic"));
    result.kuro_in(&game, &dir.0.join("kuro"));
    assert_eq!(result.problems.len(), 1);
    assert_eq!(result.games.len(), 2);
    assert_eq!(result.games[0].source, good);
    assert_eq!(result.games[1].source, channel);
    assert_eq!(result.games[0].install, result.games[1].install);
}

#[test]
fn raw_arguments_are_exclusive_and_steam_selects_its_own_entry() {
    use prelude_launch::{Entry, LaunchError};
    let dir = Folder::new();
    let candidate = dir.steam(19);
    let req = Launch::windows(candidate.install().clone());
    let raw = req.windows_raw(r#"--value "two words""#);
    assert!(raw.prepare().is_ok());
    assert!(matches!(raw.arg("extra").prepare(), Err(LaunchError::Invalid(_))));
    let steam = candidate.launch(dir.file("Steam.exe", "")).unwrap();
    let cmd = steam.prepare().unwrap();
    assert!(cmd.get_args().eq(["-applaunch", "19"]));
    assert!(matches!(steam.entry(Entry::Client).prepare(), Err(LaunchError::Unsupported(_))));
}

#[test]
fn direct_stop_targets_only_the_owned_child() {
    use prelude_launch::LaunchError;
    let dir = Folder::new();
    let name = "Prelude Owned Child 42.exe";
    fs::copy(std::env::current_exe().unwrap(), dir.0.join(name)).unwrap();
    let game = Game::new(name, name).unwrap();
    let request = Launch::windows(game.at(&dir.0).unwrap())
        .arg("--ignored").arg("--exact").arg("native::child_process");
    let gate = fs::File::create(dir.0.join("parent.lock")).unwrap();
    gate.lock().unwrap();
    let mut session = request.start().unwrap();
    let running = session.observe(&Snapshot::from_names([name]));
    let empty = session.observe(&Snapshot::from_names(["Other.exe"]));
    let busy = request.arg("\0").start();
    session.terminate_client().unwrap();
    drop(gate);
    assert!(!session.wait_dispatcher().unwrap().success());
    assert_eq!(running, Activity::Running);
    assert_eq!(empty, Activity::Running);
    assert!(matches!(busy, Err(LaunchError::Busy)));
}

#[test]
fn launcher_environment_keeps_windows_case_insensitive_edit_order() {
    use prelude_launch::Target;
    let dir = Folder::new();
    let target = Target::windows(dir.steam(34).install().clone());
    let launch = Launch::via(target, dir.file("Manager.exe", ""));
    let removed = launch.clone().env("Demo_Profile", "one").env_remove("DEMO_PROFILE").prepare().unwrap();
    assert_eq!(removed.get_envs().count(), 1);
    assert_eq!(removed.get_envs().next().unwrap().1, None);
    let set = launch.env_remove("Demo_Profile").env("DEMO_PROFILE", "two").prepare().unwrap();
    assert_eq!(set.get_envs().count(), 1);
    assert_eq!(set.get_envs().next().unwrap().1, Some(std::ffi::OsStr::new("two")));
}
