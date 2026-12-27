// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::io;
use std::path::{Path, PathBuf};

use crate::{Prefix, invalid};

/// An executable in a game's installation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Entry {
    /// The publisher's normal entry point, started in the installation root.
    #[default]
    Starter,
    /// The client itself, started in its own directory.
    Client,
}

/// The two relative executable paths and process names used to recognize a game.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Game {
    starter: PathBuf,
    client: PathBuf,
    pub(crate) images: Vec<String>,
    ambiguous_client: bool,
}

impl Game {
    /// Describe a game that starts directly from a single executable.
    pub fn single(executable: &str) -> io::Result<Self> {
        Self::new(executable, executable)
    }

    /// Supply the starter and client relative to the same folder. Either separator works.
    pub fn new(starter: &str, client: &str) -> io::Result<Self> {
        let starter = executable(starter)?;
        let client = executable(client)?;
        let mut images = vec![];
        for path in [&client, &starter] {
            let name = path.file_name().unwrap().to_str().unwrap().to_lowercase();
            if !images.contains(&name) {
                images.push(name);
            }
        }
        let ambiguous_client = starter != client && images.len() == 1;
        Ok(Self { starter, client, images, ambiguous_client })
    }

    pub(crate) fn client_name(&self) -> Option<&str> {
        (!self.ambiguous_client).then(|| self.images[0].as_str())
    }

    /// Also consider the installation in use while this executable name is running.
    pub fn with_image(mut self, name: &str) -> io::Result<Self> {
        if executable(name)?.components().count() != 1 {
            return Err(invalid("an image must be a file name"));
        }
        let name = name.to_lowercase();
        if !self.images.contains(&name) {
            self.images.push(name);
        }
        Ok(self)
    }

    /// The path under the installation root.
    pub fn path(&self, entry: Entry) -> &Path {
        match entry {
            Entry::Starter => &self.starter,
            Entry::Client => &self.client,
        }
    }

    fn check_files(&self, root: &Path, prefix: Option<&Prefix>) -> io::Result<()> {
        for entry in [Entry::Starter, Entry::Client] {
            if entry == Entry::Client && self.starter == self.client {
                break;
            }
            let path = root.join(self.path(entry)).canonicalize()?;
            if !path.starts_with(root) || !path.metadata()?.is_file() {
                return Err(invalid("executable is not a file inside the installation"));
            }
            if let Some(prefix) = prefix {
                prefix.guest_canonical(&path)?;
            }
        }
        Ok(())
    }
}

pub(crate) fn component(s: &str) -> bool {
    if s.is_empty() || s.ends_with(['.', ' ']) || s.chars().any(|c| c.is_control() || r#"<>:"/\|?*"#.contains(c)) {
        return false;
    }
    let stem = s.split('.').next().unwrap().trim_end().to_ascii_uppercase();
    if matches!(stem.as_str(), "AUX" | "NUL" | "PRN" | "CON" | "CONIN$" | "CONOUT$") {
        return false;
    }
    let port = stem.strip_prefix("COM").or_else(|| stem.strip_prefix("LPT"));
    !matches!(port, Some("1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"))
}

fn executable(s: &str) -> io::Result<PathBuf> {
    let path = PathBuf::from(s.replace('\\', "/"));
    if !s.split(['/', '\\']).all(component) || !path.extension().is_some_and(|x| x.eq_ignore_ascii_case("exe")) {
        return Err(invalid("expected a relative Windows .exe path with normal components"));
    }
    Ok(path)
}

/// A validated host folder. The same files may be used in several environments.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Install {
    root: PathBuf,
    game: Game,
}

impl Install {
    pub(crate) fn checked(game: &Game, root: PathBuf) -> io::Result<Self> {
        game.check_files(&root, None)?;
        Ok(Self { root, game: game.clone() })
    }

    /// Canonical host directory.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Game used to validate this installation.
    pub fn game(&self) -> &Game {
        &self.game
    }

    /// Absolute host path of an entry point.
    pub fn executable(&self, entry: Entry) -> PathBuf {
        self.root.join(self.game.path(entry))
    }

    /// Check the current files again before use.
    pub fn validate(&self) -> io::Result<()> {
        self.game.check_files(&self.root, None)
    }
}

/// A selected installation and its execution environment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    install: Install,
    prefix: Option<Prefix>,
}

impl Target {
    /// A native Windows installation.
    pub fn windows(install: Install) -> Self {
        Self { install, prefix: None }
    }

    /// An installation seen through an existing Proton prefix.
    pub fn proton(install: Install, prefix: Prefix) -> Self {
        Self { install, prefix: Some(prefix) }
    }

    /// Recheck both executables, prefix mappings and guest visibility before dispatch.
    pub fn validate(&self) -> io::Result<()> {
        if let Some(prefix) = self.prefix()
            && &Prefix::open(prefix.root())? != prefix {
            return Err(invalid("prefix mappings changed, select the target again"));
        }
        self.install.game.check_files(&self.install.root, self.prefix())
    }

    /// Files shared by every route to this installation.
    pub fn install(&self) -> &Install {
        &self.install
    }

    /// The selected prefix, absent on native Windows.
    pub fn prefix(&self) -> Option<&Prefix> {
        self.prefix.as_ref()
    }
}
