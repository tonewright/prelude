// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeSet;
use std::io;

use crate::Game;

/// Observation of the game in the caller's visible process namespace.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Activity {
    /// No matching image is visible and no direct client is known to be running.
    Idle,
    /// The launcher is still active and the client handoff is pending.
    Starting,
    /// A configured image is visible or a direct client is active. Names can match several installs.
    Running,
    /// Observation failed or the handoff could not be confirmed.
    Unknown,
}

/// One immutable process survey reusable across all selected games.
#[derive(Debug)]
pub struct Snapshot {
    names: BTreeSet<String>,
    problem: Option<io::Error>,
}

impl Snapshot {
    /// Capture the current process names. A failed scan can never report idle.
    pub fn capture() -> Self {
        let mut result = Self::from_names([] as [&str; 0]);
        if let Err(error) = collect(&mut result) {
            result.problem = Some(error);
        }
        result
    }

    /// Use a complete list from the caller's own process monitor.
    pub fn from_names(names: impl IntoIterator<Item = impl AsRef<str>>) -> Self {
        Self { names: names.into_iter().map(|name| name.as_ref().to_lowercase()).collect(), problem: None }
    }

    /// Represent a failed monitor query.
    pub fn failed(error: io::Error) -> Self {
        Self { names: BTreeSet::new(), problem: Some(error) }
    }

    /// Why an observation could not be completed.
    pub fn problem(&self) -> Option<&io::Error> {
        self.problem.as_ref()
    }

    /// Check every configured name, conservatively across installations and prefixes.
    pub fn activity(&self, game: &Game) -> Activity {
        self.classify(game.images.iter().any(|name| self.names.contains(name)))
    }

    /// Check image basenames without opening an installation. Reuse [Self::activity] for a known game.
    pub fn activity_for_names(&self, names: &[&str]) -> Activity {
        self.classify(names.iter().any(|name| self.names.contains(&name.to_lowercase())))
    }

    fn classify(&self, found: bool) -> Activity {
        if found {
            Activity::Running
        } else if self.problem.is_some() {
            Activity::Unknown
        } else {
            Activity::Idle
        }
    }

    pub(crate) fn client_visible(&self, game: &Game) -> bool {
        game.client_name().is_some_and(|name| self.names.contains(name))
    }

    pub(crate) fn into_error(self) -> io::Error {
        self.problem.unwrap_or_else(|| io::Error::other("incomplete process survey"))
    }

    pub(crate) fn add(&mut self, name: &str) {
        self.names.insert(name.to_lowercase());
    }
}

#[cfg(windows)]
use crate::windows::collect;

#[cfg(target_os = "linux")]
use crate::linux::collect;

#[cfg(not(any(windows, target_os = "linux")))]
fn collect(_: &mut Snapshot) -> io::Result<()> {
    Err(io::Error::from(io::ErrorKind::Unsupported))
}
