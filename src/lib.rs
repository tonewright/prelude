// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Discover and launch games on Windows and Linux.
//!
//! Build a [Game] once. Survey installations using [Steam] or [Game::locate].
//! A [Target] pairs an installation with the environment that sees its files.
//! [Launch] describes one start. [Session] tracks the handoff to the actual game.
//!
//! ```
//! use prelude_launch::{Game, Steam};
//! let game = Game::new("Start.exe", "bin/Client.exe")?;
//! let survey = Steam::system().discover(&game);
//! for candidate in survey.games() {
//!     println!("{}  {}", candidate.app_id(), candidate.install().root().display());
//! }
//! # Ok::<(), std::io::Error>(())
//! ```
//!
//! The caller selects trusted installations and programs. Discovery is read-only.
//! Running state is a conservative observation of visible processes, never a lock.

mod game;
mod launch;
mod observe;
mod prefix;
mod steam;
mod vdf;
#[cfg(windows)]
mod windows;
#[cfg(windows)]
mod shell;
#[cfg(windows)]
pub use shell::roaming;

/// Windows publisher and storefront records.
#[cfg(windows)]
pub mod records;

pub use game::{Entry, Game, Install, Target};
pub use launch::{Launch, LaunchError, Route, Session, Umu};
pub use observe::{Activity, Snapshot};
pub use prefix::{GuestPath, Prefix};
pub use steam::{Candidate, Problem, Steam, Survey};

use std::io;

fn invalid(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message)
}

fn malformed(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}
