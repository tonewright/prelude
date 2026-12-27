// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::ffi::OsStr;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use prelude_launch::{Game, LaunchTarget};

pub(super) struct Profile(PathBuf);

impl Profile {
    pub(super) fn create() -> io::Result<Self> {
        let root = std::env::temp_dir().join(format!("Prelude Demo {}", std::process::id()));
        fs::create_dir(&root)?;
        let profile = Self(root);
        fs::write(profile.0.join("Demo Starter.exe"), [])?;
        fs::write(profile.0.join("Demo Client.exe"), [])?;
        Ok(profile)
    }

    pub(super) fn target(&self) -> io::Result<LaunchTarget> {
        let game = Game::new("Demo Starter.exe", "Demo Client.exe")?;
        let files = game.at(&self.0)?;
        #[cfg(windows)]
        return Ok(LaunchTarget::windows(files));
        #[cfg(target_os = "linux")]
        {
            use std::os::unix::fs::symlink;
            let prefix = self.0.join("My Prefix");
            fs::create_dir_all(prefix.join("drive_c"))?;
            fs::create_dir(prefix.join("dosdevices"))?;
            symlink("../drive_c", prefix.join("dosdevices/c:"))?;
            symlink(files.root(), prefix.join("dosdevices/g:"))?;
            Ok(LaunchTarget::proton(files, prelude_launch::Prefix::open(prefix)?))
        }
    }
}

impl Drop for Profile {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub(super) fn receive() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let [open, path, rest @ ..] = args.as_slice() else { return Err("missing executable".into()) };
    let root = std::env::current_dir()?.canonicalize()?;
    if open != "--open" || Path::new(path) != root.join("Demo Starter.exe") {
        return Err("wrong executable or working directory".into());
    }
    let profile = std::env::var("DEMO_PROFILE")?;
    if profile != "Player One" {
        return Err("wrong profile".into());
    }
    println!("Accepted {profile} for {}", Path::new(path).display());
    match rest {
        [] if cfg!(windows) => {}
        [flag, prefix] if flag == OsStr::new("--prefix") && Path::new(prefix) == root.join("My Prefix") => {
            println!("Prefix  {}", Path::new(prefix).display());
        }
        _ => return Err("unexpected launcher arguments".into()),
    }
    Ok(())
}
