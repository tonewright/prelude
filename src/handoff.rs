// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::{Activity, Game, Session, Snapshot};

/// Evidence for one dispatched start. Never reuse this state across games or dispatches.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Handoff {
    seen_client: bool,
}

#[derive(Clone, Copy)]
pub(crate) enum DispatcherState {
    External,
    Launcher { running: bool },
    Client { running: Option<bool> },
}

impl Handoff {
    /// Start tracking a new dispatch before its client has appeared.
    pub fn new() -> Self {
        Self::default()
    }

    /// Restore only the client observation recorded for this exact dispatch.
    pub fn resume(seen_client: bool) -> Self {
        Self { seen_client }
    }

    /// Whether a distinct full client basename has been seen for this handoff.
    /// This does not identify which installation or prefix produced the process.
    pub fn seen_client(&self) -> bool {
        self.seen_client
    }

    /// Follow an externally launched game. An empty scan before the first client is inconclusive.
    pub fn observe(&mut self, game: &Game, snapshot: &Snapshot) -> Activity {
        self.update(game, snapshot, DispatcherState::External)
    }

    /// Include the dispatcher's live handle. Only this handoff's own observations count as history.
    pub fn observe_session(&mut self, session: &mut Session, snapshot: &Snapshot) -> Activity {
        let state = session.dispatcher_state();
        self.update(session.game(), snapshot, state)
    }

    pub(crate) fn update(&mut self, game: &Game, snapshot: &Snapshot, state: DispatcherState) -> Activity {
        if !self.seen_client && snapshot.client_visible(game) {
            self.seen_client = true;
            return Activity::Running;
        }
        match snapshot.activity(game) {
            Activity::Running => Activity::Running,
            Activity::Idle => match state {
                DispatcherState::Client { running: Some(true) } => Activity::Running,
                DispatcherState::Client { running: Some(false) } => Activity::Idle,
                DispatcherState::Client { running: None } => Activity::Unknown,
                _ if self.seen_client => Activity::Idle,
                DispatcherState::Launcher { running: true } => Activity::Starting,
                _ => Activity::Unknown,
            },
            _ => Activity::Unknown,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use DispatcherState::{Client, Launcher};

    fn empty() -> Snapshot {
        Snapshot::from_names([] as [&str; 0])
    }

    #[test]
    fn only_a_distinct_client_confirms_an_external_start() {
        let game = Game::new("go.exe", "bin/play.exe").unwrap().with_image("extra.exe").unwrap();
        let mut handoff = Handoff::new();
        for name in ["go.exe", "extra.exe"] {
            assert_eq!(handoff.observe(&game, &Snapshot::from_names([name])), Activity::Running);
            assert!(!handoff.seen_client());
            assert_eq!(handoff.observe(&game, &empty()), Activity::Unknown);
        }
        assert_eq!(handoff.observe(&game, &Snapshot::from_names(["PLAY.EXE"])), Activity::Running);
        let mut resumed = Handoff::resume(handoff.seen_client());
        let lost = Snapshot::failed(std::io::Error::other("scan failed"));
        assert_eq!(resumed.observe(&game, &lost), Activity::Unknown);
        assert_eq!(resumed.observe(&game, &Snapshot::from_names(["go.exe"])), Activity::Running);
        assert_eq!(resumed.observe(&game, &empty()), Activity::Idle);
        assert_eq!(Handoff::new().observe(&game, &empty()), Activity::Unknown);
    }

    #[test]
    fn a_shared_basename_cannot_prove_handoff() {
        let game = Game::new("play.exe", "bin/Play.exe").unwrap();
        let mut handoff = Handoff::new();
        assert_eq!(handoff.observe(&game, &Snapshot::from_names(["play.exe"])), Activity::Running);
        assert_eq!(handoff.observe(&game, &empty()), Activity::Unknown);
    }

    #[test]
    fn only_a_direct_handle_can_confirm_an_unseen_exit() {
        let game = Game::single("play.exe").unwrap();
        let mut handoff = Handoff::new();
        for (state, expected) in [
            (Launcher { running: true }, Activity::Starting),
            (Launcher { running: false }, Activity::Unknown),
            (Client { running: Some(true) }, Activity::Running),
            (Client { running: None }, Activity::Unknown),
            (Client { running: Some(false) }, Activity::Idle),
        ] {
            assert_eq!(handoff.update(&game, &empty(), state), expected);
        }
        let exited = Client { running: Some(false) };
        let lost = Snapshot::failed(std::io::Error::other("scan failed"));
        assert_eq!(handoff.update(&game, &lost, exited), Activity::Unknown);
        assert_eq!(handoff.update(&game, &Snapshot::from_names(["play.exe"]), exited), Activity::Running);
        assert_eq!(handoff.update(&game, &empty(), Client { running: None }), Activity::Unknown);
    }
}
