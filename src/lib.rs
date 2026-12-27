// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Discover and launch games on Windows and Linux.
//!
//! Build a [Game] once. Survey installations using [Steam] or [Game::locate].
//! Discovery returns [GameFiles]. A [LaunchTarget] pairs them with Windows or a Proton prefix.
//! [Launch] describes one start. [Session] tracks the handoff to the actual game.
//!
//! ```
//! use prelude_launch::{Activity, Game, Snapshot};
//! let game = Game::new("Start.exe", "bin/Client.exe")?;
//! let snapshot = Snapshot::from_names(["Client.exe", "Other.exe"]);
//! assert_eq!(snapshot.activity(&game), Activity::Running);
//! # Ok::<(), std::io::Error>(())
//! ```
//!
//! The caller selects trusted installations and programs. Discovery is read-only.
//! Running state is a conservative observation of visible processes, never a lock.

#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct Readme;

#[cfg(doctest)]
#[doc = include_str!("../docs/INTEGRATIONS.md")]
struct Integrations;

#[cfg(doctest)]
#[doc = include_str!("../docs/BOUNDARIES.md")]
struct Boundaries;

mod discovery;
mod game;
mod handoff;
mod game_files;
mod launch;
mod observe;
mod paths;
mod platform;
mod prefix;
mod session;

#[cfg(windows)]
pub use platform::roaming;

#[cfg(windows)]
pub use discovery::records;

pub use discovery::{Candidate, Problem, Search, Steam, Survey};
pub use game::{Entry, Game};
pub use game_files::{GameFiles, LaunchTarget};
pub use handoff::Handoff;
pub use launch::{BoundLaunch, Launch, LaunchError, Route, Umu};
pub use observe::{Activity, Snapshot};
pub use prefix::{GuestPath, Prefix};
pub use session::Session;

use std::io;

fn invalid(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message)
}

fn malformed(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}
