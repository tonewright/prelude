// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Guard the exact root or search one level. A lease failure is never a missing layout.

use std::io;
use std::path::{Path, PathBuf};

use crate::{Game, GameFiles, invalid};

mod manifest;
mod steam;
mod vdf;

/// Windows publisher and storefront records.
#[cfg(windows)]
pub mod records;

pub use steam::{Candidate, Steam, Survey};

/// A location that could not be inspected. Other records are still searched.
#[derive(Debug)]
pub struct Problem {
    /// Manifest or directory involved.
    pub path: PathBuf,
    /// Why the location could not be inspected.
    pub error: io::Error,
}

/// How far a store lookup may search below a recorded directory.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Search {
    /// Check only the recorded directory.
    #[default]
    Exact,
    /// Prefer the recorded directory, then accept one matching immediate child.
    OneLevel,
}

pub(crate) struct Located {
    pub install: GameFiles,
    pub nested: bool,
}

impl Game {
    /// Validate both executables in this exact folder, rejecting links that lead outside it.
    pub fn at(&self, root: impl AsRef<Path>) -> io::Result<GameFiles> {
        self.at_guarded(root, |_| Ok(()))
    }

    /// Acquire a lease on the canonical root before checking either executable.
    pub fn at_guarded<G>(
        &self, root: impl AsRef<Path>, acquire: impl FnMut(&Path) -> io::Result<G>,
    ) -> io::Result<GameFiles> {
        let root = root.as_ref().canonicalize()?;
        Search::Exact.resolve(self, root, acquire).map(|found| found.install)
    }

    /// Try the given folder, then its immediate children. Refuse an ambiguous choice.
    pub fn locate(&self, folder: impl AsRef<Path>) -> io::Result<GameFiles> {
        self.locate_guarded(folder, |_| Ok(()))
    }

    /// Hold a caller lease on each canonical root while checking it, including the parent
    /// while listing children. A refused lease stops the search even for a missing layout.
    pub fn locate_guarded<G>(
        &self, folder: impl AsRef<Path>, acquire: impl FnMut(&Path) -> io::Result<G>,
    ) -> io::Result<GameFiles> {
        Search::OneLevel.resolve(self, folder.as_ref().canonicalize()?, acquire).map(|found| found.install)
    }
}

impl Search {
    fn resolve<G>(
        self, game: &Game, root: PathBuf, mut acquire: impl FnMut(&Path) -> io::Result<G>,
    ) -> io::Result<Located> {
        let _parent = acquire(&root)?;
        let parent = (self == Self::OneLevel).then(|| root.clone());
        let root = match (GameFiles::checked(game, root), parent) {
            (Ok(install), _) => return Ok(Located { install, nested: false }),
            (Err(e), Some(root)) if missing_layout(&e) => root,
            (Err(e), _) => return Err(e),
        };
        let mut found = None;
        for entry in root.read_dir()? {
            let entry = entry?;
            if !entry.file_type()?.is_dir() {
                continue;
            }
            let child = match entry.path().canonicalize() {
                Err(e) if missing_layout(&e) => continue,
                other => other?,
            };
            if child.parent() != Some(&root) {
                continue;
            }
            let _guard = acquire(&child)?;
            match GameFiles::checked(game, child) {
                Ok(install) => {
                    if found.replace(install).is_some() {
                        return Err(invalid("multiple installations found, select one folder"));
                    }
                }
                Err(e) if missing_layout(&e) => {}
                Err(e) => return Err(e),
            }
        }
        found.map(|install| Located { install, nested: true })
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no matching installation"))
    }

    pub(crate) fn recorded<G>(
        self, game: &Game, folder: &Path, report_missing: bool, acquire: &mut impl FnMut(&Path) -> io::Result<G>,
    ) -> io::Result<Option<Located>> {
        let mut refused = false;
        let result = folder.canonicalize().and_then(|root| {
            self.resolve(game, root, |dir| acquire(dir).inspect_err(|_| refused = true))
        });
        match result {
            Ok(found) => Ok(Some(found)),
            Err(error) if !refused && !report_missing && missing_layout(&error) => Ok(None),
            Err(error) => Err(error),
        }
    }
}

pub(crate) fn missing_layout(error: &io::Error) -> bool {
    matches!(error.kind(), io::ErrorKind::NotFound | io::ErrorKind::NotADirectory)
}
