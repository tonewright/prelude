// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::io;
use std::path::{Path, PathBuf};

use crate::{Entry, Game, Prefix, invalid};

/// A canonical game folder and the executable layout checked at discovery. Revalidate before use.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GameFiles {
    root: PathBuf,
    game: Game,
}

impl GameFiles {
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
pub struct LaunchTarget {
    files: GameFiles,
    prefix: Option<Prefix>,
}

impl LaunchTarget {
    /// A native Windows installation.
    pub fn windows(files: GameFiles) -> Self {
        Self { files, prefix: None }
    }

    /// Game files seen through an existing Proton prefix.
    pub fn proton(files: GameFiles, prefix: Prefix) -> Self {
        Self { files, prefix: Some(prefix) }
    }

    /// Recheck both executables, prefix mappings and guest visibility before dispatch.
    pub fn validate(&self) -> io::Result<()> {
        if let Some(prefix) = self.prefix()
            && &Prefix::open(prefix.root())? != prefix {
            return Err(invalid("prefix mappings changed, select the target again"));
        }
        GameFiles::check_files(self.files.game(), self.files.root(), self.prefix())
    }

    /// Files shared by every route to this installation.
    pub fn install(&self) -> &GameFiles {
        &self.files
    }

    /// The selected prefix, absent on native Windows.
    pub fn prefix(&self) -> Option<&Prefix> {
        self.prefix.as_ref()
    }
}
