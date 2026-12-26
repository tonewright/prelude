// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::io;
use std::process::ExitStatus;

use crate::handoff::DispatcherState;
use crate::{Activity, Game, Handoff, Snapshot, Target};

#[cfg(windows)]
use crate::shell::Dispatcher;
#[cfg(not(windows))]
use std::process::Child as Dispatcher;

/// A dispatch and its observed handoff. Dropping the receipt never stops the game.
#[must_use = "keep the session to track the handoff and reap the dispatcher"]
#[derive(Debug)]
pub struct Session {
    child: Option<Dispatcher>,
    target: Target,
    direct_client: bool,
    handoff: Handoff,
    pub(crate) binding: Option<Binding>,
    exit: Option<ExitStatus>,
}

impl Session {
    pub(crate) fn new(child: Dispatcher, target: Target, direct_client: bool) -> Self {
        Self {
            child: Some(child), target, direct_client, handoff: Handoff::new(),
            binding: None, exit: None,
        }
    }

    /// Correlation ID supplied by [crate::Launch::bind], if this was a bound start.
    pub fn binding(&self) -> Option<&str> {
        self.binding.as_ref().map(|binding| binding.id.as_str())
    }

    /// Private attempt tag supplied by [crate::Launch::bind_tagged], kept out of the command.
    pub fn binding_tag(&self) -> Option<&str> {
        self.binding.as_ref()?.tag.as_deref()
    }

    /// The installation and environment selected at dispatch, available without filesystem reads.
    pub fn target(&self) -> &Target {
        &self.target
    }

    /// The game associated with the dispatcher.
    pub fn game(&self) -> &Game {
        self.target.install().game()
    }

    pub(crate) fn dispatcher_state(&mut self) -> DispatcherState {
        let running = self.dispatcher_exit().ok().map(|exit| exit.is_none());
        if self.direct_client {
            DispatcherState::Client { running }
        } else {
            DispatcherState::Launcher { running: running == Some(true) }
        }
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
        let state = self.dispatcher_state();
        self.handoff.update(self.target.install().game(), snapshot, state)
    }
}

pub(crate) struct Binding {
    pub id: String,
    pub tag: Option<String>,
}

impl std::fmt::Debug for Binding {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str("<private>")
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
