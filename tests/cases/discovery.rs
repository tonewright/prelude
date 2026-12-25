// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::Folder;
use prelude_launch::{Entry, Game, GuestPath, Steam};
use std::fs;
use std::num::NonZeroU32;

#[test]
fn rejects_windows_escape_and_device_spellings_on_every_host() {
    for s in ["../Bad.exe", "/root.exe", r"..\Bad.exe", "D:bad.exe", r"\\share\bad.exe",
              "bin//x.exe", "bin/./x.exe", "a.cmd", "AUX.exe", "com1.exe", "app.exe:x.exe",
              "dir. /app.exe", "a\0.exe"] {
        assert!(Game::new(s, "game.exe").is_err(), "{s}");
    }
    assert!(Game::new(r"bin\Computer.EXE", "π/Game.exe").is_ok());
}

#[test]
fn cannot_silently_pick_between_two_installs() {
    let dir = Folder::new();
    dir.file("One/Start.exe", "");
    dir.file("One/bin/Client.exe", "");
    dir.file("Two/Start.exe", "");
    let game = Game::new("Start.exe", r"bin\Client.exe").unwrap();
    let found = game.locate(&dir.0).unwrap();
    assert_eq!(found.executable(Entry::Client), dir.0.canonicalize().unwrap().join("One/bin/Client.exe"));
    dir.file("Two/bin/Client.exe", "");
    assert!(game.locate(&dir.0).is_err());
    fs::remove_file(found.executable(Entry::Starter)).unwrap();
    assert!(found.validate().is_err());
}

#[test]
fn guest_paths_require_a_drive_and_plain_components() {
    for s in ["a:foo", "a:/../p", r"\\?\C:\", r"X:\.\p", "m:/con", "c:/NUL.txt", "a:/a:b", "a:/foo//bar"] {
        assert!(GuestPath::parse(s).is_err(), "{s}");
    }
    assert_eq!(GuestPath::parse("d:/Mixed Case/日本語").unwrap().as_str(), r"D:\Mixed Case\日本語");
}

#[test]
fn finds_secondary_libraries_and_reports_corrupt_neighbors() {
    let primary = Folder::new();
    let secondary = Folder::new();
    let escaped = secondary.0.display().to_string().replace('\\', "\\\\");
    primary.file("steamapps/libraryfolders.vdf",
        &format!("// Steam\n\"libraryfolders\" {{ \"1\" {{ \"path\" \"{escaped}\" \"apps\" {{\"8\" \"1\"}} }} }}"));
    primary.file("steamapps/appmanifest_3.acf", r#""AppState" { "appid" "9" "installdir" "Play" }"#);
    primary.file("steamapps/appmanifest_4.acf", r#""AppState" { "appid" "4" "installdir" "../escape" }"#);
    primary.file("steamapps/appmanifest_5.acf", "unfinished");
    secondary.steam(8);
    let game = Game::new("Test Prelude.exe", "Test Prelude.exe").unwrap();
    let source = Steam::roots([&primary.0, &primary.0]);
    let survey = source.discover(&game);
    assert_eq!(survey.games().len(), 1);
    assert_eq!(survey.games()[0].app_id().get(), 8);
    assert_eq!(survey.games()[0].library(), secondary.0.canonicalize().unwrap());
    assert!(survey.games()[0].prefix_path().ends_with("steamapps/compatdata/8/pfx"));
    assert_eq!(survey.problems().len(), 3);
    let filtered = source.with_app(NonZeroU32::new(8).unwrap()).discover(&game);
    assert_eq!(filtered.games(), survey.games());
    assert!(filtered.problems().is_empty());
}

#[test]
fn explicit_steam_app_reports_stale_install_without_creating_a_prefix() {
    let dir = Folder::new();
    let candidate = dir.steam(173);
    assert!(candidate.proton().is_err());
    assert!(!candidate.prefix_path().exists());
    fs::remove_file(candidate.install().executable(Entry::Client)).unwrap();
    let survey = Steam::roots([dir.0.clone()]).with_app(candidate.app_id()).discover(candidate.install().game());
    assert_eq!(survey.problems().len(), 1);
    assert!(survey.games().is_empty());
}

#[test]
fn missing_root_does_not_hide_a_working_root() {
    let dir = Folder::new();
    let candidate = dir.steam(71);
    let survey = Steam::roots([&dir.0.join("missing"), &dir.0]).discover(candidate.install().game());
    assert_eq!(survey.problems().len(), 1);
    assert_eq!(survey.games(), &[candidate]);
}

#[test]
fn an_explicit_client_can_also_be_another_clients_library() {
    let a = Folder::new();
    let b = Folder::new();
    let c = Folder::new();
    for (from, to) in [(&a, &b), (&b, &c)] {
        let path = to.0.display().to_string().replace('\\', "\\\\");
        from.file("steamapps/libraryfolders.vdf", &format!(r#""LibraryFolders" {{ "1" "{path}" }}"#));
    }
    let candidate = c.steam(72);
    let survey = Steam::roots([&a.0, &b.0]).discover(candidate.install().game());
    assert_eq!(survey.games(), &[candidate]);
    assert!(survey.problems().is_empty());
}

#[test]
fn a_file_in_place_of_a_directory_does_not_hide_a_nested_installation() {
    let folder = Folder::new();
    folder.file("bin", "");
    folder.file("Elsewhere/bin", "");
    folder.file("Title/bin/Client.exe", "");
    let game = Game::single("bin/Client.exe").unwrap();
    let install = game.locate(&folder.0).unwrap();
    assert!(install.root().ends_with("Title"));
}
