// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! An external supervisor controls process lifetimes with pipes, without timing the handoff.

use super::Folder;
use prelude_launch::{Activity, Entry, Game, Handoff, Snapshot};
use std::fs;
use std::io::{self, BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, Command, Stdio};

#[test]
#[ignore = "inert process for external observation"]
fn image() {
    if std::env::var_os("PRELUDE_EXTERNAL_FIXTURE").is_none() {
        return;
    }
    println!("image ready");
    io::stdout().flush().unwrap();
    let mut line = String::new();
    io::stdin().read_line(&mut line).unwrap();
}

struct Image(Child);

impl Image {
    fn start(path: &Path) -> Self {
        let mut image = Self(Command::new(path)
            .args(["--exact", "external::image", "--ignored", "--nocapture"])
            .env("PRELUDE_EXTERNAL_FIXTURE", "1")
            .stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap());
        let output = BufReader::new(image.0.stdout.as_mut().unwrap());
        assert!(output.lines().any(|line| line.unwrap().ends_with("image ready")));
        image
    }

    fn finish(mut self, game: &Game) -> Snapshot {
        const MAX_EXIT_POLLS: usize = 64;

        assert!(self.0.wait().unwrap().success());
        drop(self);
        // Windows may still list the image after the process handle signals exit.
        for _ in 0..MAX_EXIT_POLLS {
            let snapshot = Snapshot::capture();
            assert!(snapshot.problem().is_none(), "{:?}", snapshot.problem());
            match snapshot.activity(game) {
                Activity::Idle => return snapshot,
                Activity::Running => std::thread::sleep(std::time::Duration::from_millis(1)),
                other => panic!("unexpected activity after exit: {other:?}"),
            }
        }
        panic!("fixture remained visible after exit: {game:?}");
    }
}

impl Drop for Image {
    fn drop(&mut self) {
        let _ = self.0.wait();
    }
}

fn executable(folder: &Folder, relative: &str) {
    let path = folder.0.join(relative);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    // A concurrent fork can inherit a writable copy and make exec fail with ETXTBSY.
    #[cfg(target_os = "linux")]
    fs::hard_link(std::env::current_exe().unwrap(), path).unwrap();
    #[cfg(windows)]
    fs::copy(std::env::current_exe().unwrap(), path).unwrap();
}

fn failed() -> Snapshot {
    Snapshot::failed(io::Error::other("monitor unavailable"))
}

#[test]
fn external_wrapper_exit_leaves_the_dispatch_pending_for_a_late_client() {
    let folder = Folder::new();
    // Linux shortens the wrapper's thread name to the client's entire basename.
    let basename = format!("pre{:08x}.exe", std::process::id());
    let wrapper = format!("{basename}-wrapper.exe");
    let client = format!("bin/{basename}");
    executable(&folder, &format!("title/{wrapper}"));
    executable(&folder, &format!("title/{client}"));
    let game = Game::new(&wrapper, &client).unwrap();
    assert_eq!(Snapshot::capture().activity(&game), Activity::Idle);
    let mut visited = Vec::new();
    let install = game.locate_guarded(&folder.0, |root| {
        visited.push(root.to_owned());
        Ok(())
    }).unwrap();
    assert_eq!(visited, [folder.0.canonicalize().unwrap(), folder.0.join("title").canonicalize().unwrap()]);
    assert_eq!(install.game(), &game);

    let mut launch = Handoff::new();
    let starter = Image::start(&install.executable(Entry::Starter));
    assert_eq!(launch.observe(&game, &Snapshot::capture()), Activity::Running);
    assert!(!launch.seen_client(), "a wrapper alone must never confirm the client");
    let gap = starter.finish(&game);
    assert_eq!(launch.observe(&game, &failed()), Activity::Unknown);
    assert_eq!(launch.observe(&game, &gap), Activity::Unknown);

    let mut resumed = Handoff::resume(launch.seen_client());
    assert_eq!(resumed.observe(&game, &Snapshot::capture()), Activity::Unknown);
    let client = Image::start(&install.executable(Entry::Client));
    assert_eq!(resumed.observe(&game, &Snapshot::capture()), Activity::Running);
    assert!(resumed.seen_client());
    let empty = client.finish(&game);
    let mut finished = Handoff::resume(resumed.seen_client());
    assert_eq!(finished.observe(&game, &failed()), Activity::Unknown);
    assert_eq!(finished.observe(&game, &empty), Activity::Idle);
}

#[test]
fn external_single_image_requires_the_client_even_with_an_extra_busy_image() {
    let folder = Folder::new();
    let name = format!("Prelude One Image {}.exe", std::process::id());
    executable(&folder, &name);
    let extra = format!("Other Launcher {}.exe", std::process::id());
    let game = Game::single(&name).unwrap().with_image(&extra).unwrap();
    let install = game.at(&folder.0).unwrap();
    assert_eq!(install.executable(Entry::Starter), install.executable(Entry::Client));
    let mut launch = Handoff::new();
    let launcher = Snapshot::from_names([extra.to_uppercase()]);
    assert_eq!(launch.observe(&game, &launcher), Activity::Running);
    assert!(!launch.seen_client());
    assert_eq!(launch.observe(&game, &Snapshot::capture()), Activity::Unknown);
    let client = Image::start(&install.executable(Entry::Client));
    assert_eq!(launch.observe(&game, &Snapshot::capture()), Activity::Running);
    assert!(launch.seen_client());
    let empty = client.finish(&game);
    assert_eq!(launch.observe(&game, &launcher), Activity::Running);
    assert_eq!(launch.observe(&game, &empty), Activity::Idle);
}
