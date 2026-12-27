// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::io;
use std::process::ExitStatus;

use crate::launch::Binding;
use crate::platform::{Dispatcher, DispatcherState};
use crate::{Activity, Game, Handoff, LaunchTarget, Snapshot};

/// A dispatch and its observed handoff. Dropping the receipt never stops the game.
#[must_use = "keep the session to track the handoff and reap the dispatcher"]
#[derive(Debug)]
pub struct Session {
    dispatcher: Dispatcher,
    target: LaunchTarget,
    handoff: Handoff,
    binding: Option<Binding>,
}

impl Session {
    pub(crate) fn new(dispatcher: Dispatcher, target: LaunchTarget, binding: Option<Binding>) -> Self {
        Self { dispatcher, target, binding, handoff: Handoff::new() }
    }

    /// Correlation ID supplied by [crate::Launch::bind], if this was a bound start.
    pub fn binding(&self) -> Option<&str> {
        self.binding.as_ref().map(Binding::id)
    }

    /// Private attempt tag supplied by [crate::Launch::bind_tagged], kept out of the command.
    pub fn binding_tag(&self) -> Option<&str> {
        self.binding.as_ref()?.tag()
    }

    /// The installation and environment selected at dispatch, available without filesystem reads.
    pub fn target(&self) -> &LaunchTarget {
        &self.target
    }

    /// The game associated with the dispatcher.
    pub fn game(&self) -> &Game {
        self.target.install().game()
    }

    pub(crate) fn dispatcher_state(&mut self) -> DispatcherState {
        self.dispatcher.state()
    }

    /// ID of the directly started process. It may be a launcher.
    pub fn dispatcher_id(&self) -> u32 {
        self.dispatcher.id()
    }

    /// Check the launcher's exit status without blocking.
    pub fn dispatcher_exit(&mut self) -> io::Result<Option<ExitStatus>> {
        self.dispatcher.try_wait()
    }

    /// Wait for the process we started. Steam or a wrapper can exit before the game appears.
    pub fn wait_dispatcher(&mut self) -> io::Result<ExitStatus> {
        self.dispatcher.wait()
    }

    /// Forcibly end only a directly started Windows client by its owned handle.
    /// Obtain user confirmation first. Wrappers and shared launchers are never eligible.
    pub fn terminate_client(&mut self) -> io::Result<()> {
        self.dispatcher.terminate_client()
    }

    /// Copy the observations made by [Self::observe] for a handover to another monitor.
    /// This excludes handles and observations made with a separate [Handoff::observe_session].
    pub fn handoff(&self) -> Handoff {
        self.handoff
    }

    /// Reconcile this request with a fresh shared snapshot.
    /// An owned Windows client supplies direct evidence. A wrapper's exit alone leaves the outcome unknown.
    pub fn observe(&mut self, snapshot: &Snapshot) -> Activity {
        let state = self.dispatcher_state();
        self.handoff.update(self.target.install().game(), snapshot, state)
    }
}
