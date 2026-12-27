// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::io;
use std::path::{Path, PathBuf};

use crate::{Entry, Game, Prefix, invalid};

/// A validated host folder. The same files may be used in several environments.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Install {
    root: PathBuf,
    game: Game,
}

impl Install {
    pub(crate) fn checked(game: &Game, root: PathBuf) -> io::Result<Self> {
        Self::check_files(game, &root, None)?;
        Ok(Self { root, game: game.clone() })
    }

    fn check_files(game: &Game, root: &Path, prefix: Option<&Prefix>) -> io::Result<()> {
        for entry in [Entry::Starter, Entry::Client] {
            if entry == Entry::Client && game.path(Entry::Starter) == game.path(Entry::Client) {
                break;
            }
            let path = root.join(game.path(entry)).canonicalize()?;
            if !path.starts_with(root) || !path.metadata()?.is_file() {
                return Err(invalid("executable is not a file inside the installation"));
            }
            if let Some(prefix) = prefix {
                prefix.check_guest(&path)?;
            }
        }
        Ok(())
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
        Self::check_files(&self.game, &self.root, None)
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
        Install::check_files(self.install.game(), self.install.root(), self.prefix())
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
