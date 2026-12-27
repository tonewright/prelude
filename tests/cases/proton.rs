// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::Folder;
use prelude_launch::{Activity, Entry, Game, GuestPath, Launch, LaunchError, LaunchTarget, Prefix, Route, Snapshot, Umu};
use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::PathBuf;

pub(super) fn prefix(dir: &Folder, relative: &str) -> Prefix {
    let path = dir.0.join(relative);
    fs::create_dir_all(path.join("drive_c/users/Guest Name/AppData/Roaming")).unwrap();
    fs::create_dir_all(path.join("dosdevices")).unwrap();
    symlink("../drive_c", path.join("dosdevices/c:")).unwrap();
    symlink(&dir.0, path.join("dosdevices/y:")).unwrap();
    Prefix::open(path).unwrap()
}

fn script(dir: &Folder, file: &str, body: &str) -> PathBuf {
    let path = dir.file(file, &format!("#!/bin/sh\nset -eu\n{body}\n"));
    fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
    path
}

#[test]
fn most_specific_mapping_round_trips_without_z_or_a_default_user() {
    let dir = Folder::new();
    let env = prefix(&dir, "prefix");
    let file = dir.file("Mods 1/日本語.ini", "");
    let guest = env.guest(&file).unwrap();
    assert_eq!(guest.as_str(), r"Y:\Mods 1\日本語.ini");
    assert_eq!(env.host(&guest).unwrap(), file);
    let roaming = env.roaming("Guest Name").unwrap();
    assert_eq!(env.guest(roaming).unwrap().as_str(), r"C:\users\Guest Name\AppData\Roaming");
    assert!(env.local("Guest Name").is_err());
    let local = env.root().join("drive_c/users/Guest Name/AppData/Local");
    fs::create_dir(&local).unwrap();
    assert_eq!(env.local("Guest Name").unwrap(), local);
    assert!(env.local("../Guest Name").is_err());
    assert!(env.guest(dir.0.parent().unwrap()).is_err());
    assert!(env.host(&GuestPath::parse("Z:/").unwrap()).is_err());
}

#[test]
fn linked_files_outside_a_drive_or_game_are_refused() {
    let dir = Folder::new();
    let env = prefix(&dir, "pfx");
    let file = dir.file("source.exe", "");
    let link = env.root().join("drive_c/escape.exe");
    symlink(&file, link).unwrap();
    assert!(env.host(&GuestPath::parse("C:/escape.exe").unwrap()).is_err());
    let game = Game::new("escape.exe", "escape.exe").unwrap();
    assert!(game.at(env.root().join("drive_c")).is_err());
}

#[test]
fn steam_dispatch_uses_the_manifest_and_rechecks_it() {
    let dir = Folder::new();
    let candidate = dir.steam(47);
    prefix(&dir, "steamapps/compatdata/47/pfx");
    let steam = script(&dir, "fake steam", r#"printf "%s\n" "$@" > "$0.args""#);
    let request = candidate.launch(steam).unwrap();
    let mut session = request.clone().bind("private-id".into()).start().unwrap();
    assert_eq!(session.binding(), Some("private-id"));
    assert_eq!(session.binding_tag(), None);
    assert_eq!(session.target(), request.target());
    assert!(!format!("{session:?}").contains("private-id"));
    assert_eq!(session.terminate_client().unwrap_err().kind(), std::io::ErrorKind::Unsupported);
    assert!(session.wait_dispatcher().unwrap().success());
    assert_eq!(fs::read_to_string(dir.0.join("fake steam.args")).unwrap(), "-applaunch\n47\n");
    let mut before = session.handoff();
    assert_eq!(session.observe(&Snapshot::from_names(["Test Prelude.exe"])), Activity::Running);
    assert_eq!(session.observe(&Snapshot::from_names(["Other.exe"])), Activity::Idle);
    assert_eq!(before.observe(session.game(), &Snapshot::from_names(["Other.exe"])), Activity::Unknown);
    let mut saved = session.handoff();
    assert!(saved.seen_client());
    assert_eq!(saved.observe(session.game(), &Snapshot::from_names(["Other.exe"])), Activity::Idle);
    let mut durable = prelude_launch::Handoff::new();
    let empty = Snapshot::from_names(["Other.exe"]);
    assert_eq!(durable.observe_session(&mut session, &empty), Activity::Unknown);
    let visible = Snapshot::from_names(["Test Prelude.exe"]);
    assert_eq!(durable.observe_session(&mut session, &visible), Activity::Running);
    assert_eq!(durable.observe_session(&mut session, &empty), Activity::Idle);
    dir.file("steamapps/appmanifest_47.acf", r#""AppState" { "appid" "47" "installdir" "Moved" }"#);
    assert!(matches!(request.prepare(), Err(LaunchError::Invalid(_))));
}

#[test]
fn umu_preserves_arguments_and_does_not_confuse_dispatcher_exit_with_game_exit() {
    let dir = Folder::new();
    let starter = "Prelude Wrapper 390.exe";
    let client = "Prelude Client 390.exe";
    dir.file(starter, "");
    let executable = dir.file(&format!("Bin/{client}"), "");
    let game = Game::new(starter, &format!("Bin/{client}")).unwrap();
    let env = prefix(&dir, "User Prefix");
    let install = game.at(&dir.0).unwrap();
    dir.file("Custom build/proton", "");
    let distribution = dir.0.join("Custom build");
    let script = script(&dir, "test umu", r#"printf "%s\n" "$WINEPREFIX" "$PROTONPATH" "$GAMEID" "$STORE" "$PWD" "$@" > "$0.args""#);
    let runner = Umu::new(script, &distribution).game_id("umu-demo").store("example");
    let request = Launch::umu(install, env.clone(), runner).entry(Entry::Client).arg("two words").arg("$(false)");
    let mut session = request.start().unwrap();
    assert!(session.wait_dispatcher().unwrap().success());
    let args = fs::read_to_string(dir.0.join("test umu.args")).unwrap();
    assert_eq!(args, format!("{}\n{}\numu-demo\nexample\n{}\n{}\ntwo words\n$(false)\n",
        env.root().display(), distribution.display(), executable.parent().unwrap().display(), executable.display()));
    let empty = Snapshot::from_names(["Other"]);
    assert_eq!(session.observe(&Snapshot::from_names([starter])), Activity::Running);
    assert_eq!(session.observe(&empty), Activity::Unknown);
    assert_eq!(session.observe(&Snapshot::from_names([client])), Activity::Running);
    assert_eq!(session.observe(&Snapshot::failed(std::io::Error::other("lost"))), Activity::Unknown);
    assert_eq!(session.observe(&empty), Activity::Idle);
    fs::remove_file(env.root().join("dosdevices/y:")).unwrap();
    assert!(matches!(request.prepare(), Err(LaunchError::Invalid(_))));
}

#[test]
fn a_live_linux_process_with_a_short_comm_and_long_windows_argv_zero_is_detected() {
    use std::io::{BufRead, BufReader};
    use std::process::{Command, Stdio};
    let mut child = Command::new("/bin/bash")
        .args(["-c", r#"exec -a 'D:\Folder\DistinctiveGuestImage.exe' /bin/bash -c 'echo ready; read -r value'"#])
        .stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    let mut line = String::new();
    BufReader::new(child.stdout.take().unwrap()).read_line(&mut line).unwrap();
    assert_eq!(line.trim(), "ready");
    let snapshot = Snapshot::capture();
    drop(child.stdin.take());
    child.wait().unwrap();
    let game = Game::new("Start.exe", "DistinctiveGuestImage.exe").unwrap();
    assert_eq!(snapshot.activity(&game), Activity::Running);
}

#[test]
fn external_selection_keeps_both_steam_routes_to_one_installation() {
    let dir = Folder::new();
    let first = dir.steam(72);
    let second = dir.steam(73);
    let left = prefix(&dir, "steamapps/compatdata/72/pfx");
    let right = prefix(&dir, "steamapps/compatdata/73/pfx");
    let game = Game::single("Test Prelude.exe").unwrap();
    let survey = prelude_launch::Steam::roots([&dir.0]).discover_guarded(&game, |root| {
        assert_eq!(root, first.install().root());
        Ok(())
    });
    assert!(survey.problems().is_empty());
    assert_eq!(survey.games(), &[first, second]);
    let [a, b] = survey.games() else { panic!("expected both candidates") };
    assert_eq!(a.install(), b.install());
    let steam = script(&dir, "steam", "exit 0");
    let one = a.launch(&steam).unwrap();
    let two = b.launch(&steam).unwrap();
    assert_eq!(one.target().prefix(), Some(&left));
    assert_eq!(two.target().prefix(), Some(&right));
    assert_ne!(one.target(), two.target());
    for (request, selected) in [(&one, a), (&two, b)] {
        assert!(matches!(request.route(), Route::Steam { candidate, .. } if candidate == selected));
        let cmd = request.prepare().unwrap();
        assert!(cmd.get_args().eq(["-applaunch", &selected.app_id().to_string()]));
        let external = Launch::new(request.target().clone(), Route::External);
        assert_eq!(external.target(), request.target());
        assert!(matches!(external.prepare(), Err(LaunchError::Unsupported(_))));
    }
    let wrong = Launch::new(one.target().clone(), two.route().clone());
    assert!(matches!(wrong.prepare(), Err(LaunchError::Invalid(_))));
    fs::remove_file(right.root().join("dosdevices/y:")).unwrap();
    assert!(matches!(two.prepare(), Err(LaunchError::Invalid(_))));
    assert!(one.prepare().is_ok());
}

#[test]
fn steam_refuses_a_different_prefix_even_when_both_map_the_installation() {
    let dir = Folder::new();
    let candidate = dir.steam(72);
    prefix(&dir, "steamapps/compatdata/72/pfx");
    let target = LaunchTarget::proton(candidate.install().clone(), prefix(&dir, "alternate"));
    let program = script(&dir, "steam", "exit 1");
    let route = Route::Steam { program, candidate };
    let request = Launch::new(target, route);
    assert!(matches!(request.prepare(), Err(LaunchError::Invalid(_))));
}

#[test]
fn a_failed_dispatch_does_not_confirm_idle() {
    let dir = Folder::new();
    let candidate = dir.steam(47);
    prefix(&dir, "steamapps/compatdata/47/pfx");
    let req = candidate.launch(script(&dir, "steam", "exit 7")).unwrap();
    let mut session = req.start().unwrap();
    assert_eq!(session.wait_dispatcher().unwrap().code(), Some(7));
    assert_eq!(session.observe(&Snapshot::from_names(["Other.exe"])), Activity::Unknown);
}

#[test]
fn shared_image_names_cannot_confirm_the_client_handoff() {
    let dir = Folder::new();
    dir.file("Play 39.exe", "");
    dir.file("bin/play 39.EXE", "");
    dir.file("runner/proton", "");
    let game = Game::new("Play 39.exe", "bin/play 39.EXE").unwrap().with_image("Other39.exe").unwrap();
    let target = LaunchTarget::proton(game.at(&dir.0).unwrap(), prefix(&dir, "pfx"));
    let umu = Umu::new(script(&dir, "umu", "exit 0"), dir.0.join("runner"));
    let mut session = Launch::new(target, Route::Umu(umu)).start().unwrap();
    assert!(session.wait_dispatcher().unwrap().success());
    assert_eq!(session.observe(&Snapshot::from_names(["Play 39.exe"])), Activity::Running);
    assert_eq!(session.observe(&Snapshot::from_names(["Other.exe"])), Activity::Unknown);
}

#[test]
fn a_launcher_gets_only_its_own_arguments_and_child_variables() {
    let dir = Folder::new();
    let game = Game::single("My Game 981.exe").unwrap();
    dir.file("My Game 981.exe", "");
    let env = prefix(&dir, "My Prefix");
    let target = LaunchTarget::proton(game.at(&dir.0).unwrap(), env.clone());
    let manager = script(&dir, "Own Launcher", r#"printf "%s\n" "$PWD" "$Demo_Profile" "${DEMO_PROFILE-unset}" "$@" > "$0.args""#);
    let prior = std::env::var_os("Demo_Profile");
    let outside = Folder::new();
    let launch = Launch::via(target, manager)
        .current_dir(&outside.0)
        .env("Demo_Profile", "A B").env_remove("DEMO_PROFILE")
        .arg("--profile").arg("$(false)");
    assert!(matches!(launch.clone().current_dir("relative").prepare(), Err(LaunchError::Invalid(_))));
    assert!(matches!(launch.clone().current_dir(dir.0.join("missing")).prepare(), Err(LaunchError::Invalid(_))));
    let mut session = launch.start().unwrap();
    assert!(session.wait_dispatcher().unwrap().success());
    assert_eq!(std::env::var_os("Demo_Profile"), prior);
    assert_eq!(fs::read_to_string(dir.0.join("Own Launcher.args")).unwrap(),
        format!("{}\nA B\nunset\n--profile\n$(false)\n", outside.0.display()));
    assert_eq!(session.terminate_client().unwrap_err().kind(), std::io::ErrorKind::Unsupported);
    let empty = Snapshot::from_names(["Other.exe"]);
    assert_eq!(session.observe(&empty), Activity::Unknown);
    assert_eq!(session.observe(&Snapshot::from_names(["My Game 981.exe"])), Activity::Running);
    assert_eq!(session.observe(&empty), Activity::Idle);
    fs::remove_file(env.root().join("dosdevices/y:")).unwrap();
    assert!(matches!(launch.start(), Err(LaunchError::Invalid(_))));
}

#[test]
fn runner_options_cannot_replace_the_selected_umu_environment() {
    let dir = Folder::new();
    let candidate = dir.steam(95);
    let env = prefix(&dir, "steamapps/compatdata/95/pfx");
    dir.file("Custom build/proton", "");
    let program = script(&dir, "umu-run", r#"printf "%s" "$DEMO_OPTION" > "$0.args""#);
    let runner = Umu::new(&program, dir.0.join("Custom build"));
    let request = Launch::umu(candidate.install().clone(), env, runner);
    for key in ["WINEPREFIX", "PROTONPATH", "GAMEID", "STORE", "", "key=value", "bad\0key"] {
        assert!(matches!(request.clone().env(key, "override").prepare(), Err(LaunchError::Invalid(_))));
        assert!(matches!(request.clone().env_remove(key).prepare(), Err(LaunchError::Invalid(_))));
    }
    assert!(matches!(request.clone().env("NAME", "bad\0value").prepare(), Err(LaunchError::Invalid(_))));
    assert!(matches!(request.clone().current_dir(&dir.0).prepare(), Err(LaunchError::Unsupported(_))));
    let steam = candidate.launch(&program).unwrap().env("NAME", "value");
    assert!(matches!(steam.prepare(), Err(LaunchError::Unsupported(_))));
    let mut launched = request.env("DEMO_OPTION", "literal text").start().unwrap();
    assert!(launched.wait_dispatcher().unwrap().success());
    assert_eq!(fs::read_to_string(dir.0.join("umu-run.args")).unwrap(), "literal text");
}

#[test]
fn a_mapped_starter_cannot_hide_an_unmapped_client() {
    let dir = Folder::new();
    dir.file("game/boot/Start.exe", "");
    dir.file("game/bin/Client.exe", "");
    dir.file("build/proton", "");
    let game = Game::new("boot/Start.exe", "bin/Client.exe").unwrap();
    let install = game.at(dir.0.join("game")).unwrap();
    let env = prefix(&dir, "prefix");
    let drive = env.root().join("dosdevices/y:");
    fs::remove_file(&drive).unwrap();
    symlink(dir.0.join("game/boot"), &drive).unwrap();
    let selected = Prefix::open(env.root()).unwrap();
    let umu = Umu::new(dir.file("umu", ""), dir.0.join("build"));
    let request = Launch::umu(install, selected, umu);
    assert!(matches!(request.prepare(), Err(LaunchError::Invalid(_))));
}

#[test]
fn a_linked_child_cannot_expand_a_store_search() {
    let dir = Folder::new();
    dir.file("real/App.exe", "");
    fs::create_dir(dir.0.join("recorded")).unwrap();
    symlink(dir.0.join("real"), dir.0.join("recorded/Link")).unwrap();
    assert!(Game::single("App.exe").unwrap().locate(dir.0.join("recorded")).is_err());
}
