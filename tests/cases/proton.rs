// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::Folder;
use prelude_launch::{Activity, Entry, Game, GuestPath, Launch, LaunchError, Prefix, Route, Snapshot, Target, Umu};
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
    let mut session = request.start().unwrap();
    assert_eq!(session.terminate_client().unwrap_err().kind(), std::io::ErrorKind::Unsupported);
    assert!(session.wait_dispatcher().unwrap().success());
    assert_eq!(fs::read_to_string(dir.0.join("fake steam.args")).unwrap(), "-applaunch\n47\n");
    assert_eq!(session.observe(&Snapshot::from_names(["Test Prelude.exe"])), Activity::Running);
    assert_eq!(session.observe(&Snapshot::from_names(["Other.exe"])), Activity::Idle);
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
fn steam_refuses_a_different_prefix_even_when_both_map_the_installation() {
    let dir = Folder::new();
    let candidate = dir.steam(72);
    prefix(&dir, "steamapps/compatdata/72/pfx");
    let target = Target::proton(candidate.install().clone(), prefix(&dir, "alternate"));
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
    let target = Target::proton(game.at(&dir.0).unwrap(), prefix(&dir, "pfx"));
    let umu = Umu::new(script(&dir, "umu", "exit 0"), dir.0.join("runner"));
    let mut session = Launch::new(target, Route::Umu(umu)).start().unwrap();
    assert!(session.wait_dispatcher().unwrap().success());
    assert_eq!(session.observe(&Snapshot::from_names(["Play 39.exe"])), Activity::Running);
    assert_eq!(session.observe(&Snapshot::from_names(["Other.exe"])), Activity::Unknown);
}
