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
              "CoM¹.exe", "lpT3.exe", "conin$.exe", "CONOUT$.EXE",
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
fn guarded_discovery_never_treats_a_denied_lease_as_a_missing_game() {
    use std::io::{Error, ErrorKind};
    let dir = Folder::new();
    let a = dir.steam(19);
    let b = dir.steam(20);
    let game = a.install().game();
    let root = a.install().root();
    let mut visits = 0;
    let survey = Steam::roots([&dir.0]).discover_guarded(game, |path| {
        assert_eq!(path, root);
        visits += 1;
        if visits == 1 { Err(Error::from(ErrorKind::NotFound)) } else { Ok(()) }
    });
    assert_eq!(survey.games(), &[b]);
    assert_eq!(survey.problems().len(), 1);
    assert!(survey.problems()[0].path.ends_with("appmanifest_19.acf"));
    let parent = root.parent().unwrap();
    dir.file("steamapps/common/Other/Test Prelude.exe", "");
    let error = game.locate_guarded(parent, |path| {
        if path == root { Err(Error::from(ErrorKind::PermissionDenied)) } else { Ok(()) }
    }).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::PermissionDenied);
}

#[test]
fn folder_leases_nest_under_the_parent_and_end_before_the_next_child() {
    use std::cell::Cell;
    struct Lease<'a>(&'a Cell<usize>);
    impl Drop for Lease<'_> {
        fn drop(&mut self) { self.0.set(self.0.get() - 1); }
    }
    let active = Cell::new(0);
    let dir = Folder::new();
    dir.file("Other/ignore", "");
    dir.file("Title/Game.exe", "");
    let parent = dir.0.canonicalize().unwrap();
    Game::single("Game.exe").unwrap().locate_guarded(&parent, |path| {
        assert_eq!(active.get(), usize::from(path != parent));
        active.set(active.get() + 1);
        Ok(Lease(&active))
    }).unwrap();
    assert_eq!(active.get(), 0);
}

#[test]
fn launch_review_distinguishes_game_options_from_launcher_options() {
    use prelude_launch::{Launch, Route};
    let dir = Folder::new();
    let candidate = dir.steam(45);
    let direct = Launch::windows(candidate.install().clone()).entry(Entry::Client).arg("one two");
    assert_eq!(direct.selected_entry(), Entry::Client);
    assert_eq!(direct.game_arguments().unwrap(), ["one two"]);
    assert!(!direct.requests_consent());
    let wrapper = Launch::via(direct.target().clone(), "wrapper").arg("one two");
    assert!(matches!(wrapper.route(), Route::Launcher { .. }));
    assert!(wrapper.game_arguments().is_none());
    #[cfg(windows)]
    {
        let raw = Launch::windows(candidate.install().clone()).windows_raw("one two").windows_consent();
        assert!(raw.game_arguments().is_none());
        assert!(raw.requests_consent());
        assert!(!wrapper.windows_consent().requests_consent());
    }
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

#[test]
fn guarded_exact_lookup_propagates_refusal_before_checking_files() {
    let dir = Folder::new();
    let error = Game::single("App.exe").unwrap().at_guarded(&dir.0, |root| {
        assert_eq!(root, dir.0.canonicalize().unwrap());
        Err::<(), _>(std::io::ErrorKind::PermissionDenied.into())
    }).unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::PermissionDenied);
}

#[test]
fn steam_subfolders_are_opt_in_unique_and_bound_to_the_recorded_parent() {
    use prelude_launch::{LaunchError, Search};
    let dir = Folder::new();
    let game = Game::single("App.exe").unwrap();
    let manifest = "steamapps/appmanifest_35.acf";
    dir.file(manifest, r#""AppState" { "appid" "35" "installdir" "Container" }"#);
    let base = "steamapps/common/Container";
    let nested = dir.file(&format!("{base}/Title/App.exe"), "");
    let root = dir.0.join(base).canonicalize().unwrap();
    let store = Steam::roots([&dir.0]);
    assert!(store.discover(&game).games().is_empty());
    let store = store.with_search(Search::OneLevel);
    let mut visits = Vec::new();
    let survey = store.discover_guarded(&game, |path| {
        visits.push(path.to_owned());
        Ok(())
    });
    let child = root.join("Title");
    assert_eq!(visits, [root.as_path(), child.as_path()]);
    assert!(survey.problems().is_empty());
    let [candidate] = survey.games() else { panic!("expected one nested game") };
    assert_eq!(candidate.install().root(), child);
    let denied = store.discover_guarded(&game, |path| {
        if path == child { Err(std::io::ErrorKind::NotFound.into()) } else { Ok(()) }
    });
    assert!(denied.games().is_empty());
    assert_eq!(denied.problems().len(), 1);
    #[cfg(target_os = "linux")]
    super::proton::prefix(&dir, "steamapps/compatdata/35/pfx");
    let launch = candidate.launch(dir.file("Steam.exe", "")).unwrap();
    assert!(candidate.is_nested());
    assert!(matches!(launch.prepare(), Err(LaunchError::Unsupported(_))));
    let other = dir.file(&format!("{base}/Other/App.exe"), "");
    let ambiguous = store.discover(&game);
    assert!(ambiguous.games().is_empty());
    assert_eq!(ambiguous.problems().len(), 1);
    let direct = dir.file(&format!("{base}/App.exe"), "");
    assert_eq!(store.discover(&game).games()[0].install().root(), root);
    for file in [direct, nested, other] {
        fs::remove_file(file).unwrap();
    }
    dir.file(&format!("{base}/Other/TooDeep/App.exe"), "");
    let missing = store.discover(&game);
    assert!(missing.games().is_empty());
    assert_eq!(missing.problems().len(), 1);
    assert!(matches!(launch.prepare(), Err(LaunchError::Unsupported(_))));
}
