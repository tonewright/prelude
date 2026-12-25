// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::io;
use std::process::ExitStatus;

use crate::{Activity, Game, Snapshot};

#[cfg(windows)]
use crate::shell::Dispatcher;
#[cfg(not(windows))]
use std::process::Child as Dispatcher;

/// A dispatch and its observed handoff. Dropping the receipt never stops the game.
#[must_use = "keep the session to track the handoff and reap the dispatcher"]
#[derive(Debug)]
pub struct Session {
    child: Option<Dispatcher>,
    game: Game,
    direct_client: bool,
    seen_client: bool,
    exit: Option<ExitStatus>,
}

impl Session {
    pub(crate) fn new(child: Dispatcher, game: Game, direct_client: bool) -> Self {
        Self { child: Some(child), game, direct_client, seen_client: false, exit: None }
    }

    /// ID of the directly started process. It may be a launcher.
    pub fn dispatcher_id(&self) -> u32 {
        self.child.as_ref().unwrap().id()
    }

    /// Check the launcher's exit status without blocking.
    pub fn dispatcher_exit(&mut self) -> io::Result<Option<ExitStatus>> {
        if self.exit.is_none() {
            self.exit = self.child.as_mut().unwrap().try_wait()?;
        }
        Ok(self.exit)
    }

    /// Wait for the process we started. Steam or a wrapper can exit before the game appears.
    pub fn wait_dispatcher(&mut self) -> io::Result<ExitStatus> {
        if let Some(exit) = self.exit {
            return Ok(exit);
        }
        let exit = self.child.as_mut().unwrap().wait()?;
        self.exit = Some(exit);
        Ok(exit)
    }

    /// Forcibly end only a directly started Windows client by its owned handle.
    /// Obtain user confirmation first. Wrappers and shared launchers are never eligible.
    pub fn terminate_client(&mut self) -> io::Result<()> {
        if !self.direct_client {
            return Err(io::Error::new(io::ErrorKind::Unsupported, "no direct client handle"));
        }
        self.child.as_mut().unwrap().kill()
    }

    /// Reconcile this request with a fresh shared snapshot.
    /// An owned Windows client supplies direct evidence. A wrapper's exit alone leaves the outcome unknown.
    pub fn observe(&mut self, snapshot: &Snapshot) -> Activity {
        let dispatcher = self.dispatcher_exit();
        if snapshot.client_visible(&self.game) {
            self.seen_client = true;
        }
        match snapshot.activity(&self.game) {
            Activity::Running => Activity::Running,
            Activity::Idle if self.direct_client => match dispatcher {
                Ok(None) => Activity::Running,
                Ok(Some(_)) => Activity::Idle,
                Err(_) => Activity::Unknown,
            },
            Activity::Idle if self.seen_client => Activity::Idle,
            Activity::Idle if matches!(dispatcher, Ok(None)) => Activity::Starting,
            _ => Activity::Unknown,
        }
    }
}

#[cfg(unix)]
impl Drop for Session {
    fn drop(&mut self) {
        if let Some(mut child) = self.child.take()
            && self.exit.is_none() && matches!(child.try_wait(), Ok(None)) {
            let _ = std::thread::Builder::new().name("prelude-wait".into()).spawn(move || {
                let _ = child.wait();
            });
        }
    }
}
