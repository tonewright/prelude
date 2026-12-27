// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::ffi::OsString;
use std::fmt;
use std::io;
use std::path::PathBuf;
use std::process::Command;

use crate::platform::Dispatcher;
use crate::{Activity, Entry, Game, GameFiles, LaunchTarget, Prefix, Session, Snapshot};

mod route;

pub use route::{Route, Umu};

/// Why the launch was refused or failed.
#[derive(Debug)]
#[non_exhaustive]
pub enum LaunchError {
    /// At least one configured image is already active.
    Busy,
    /// No reliable observation was available.
    Unknown(io::Error),
    /// The route cannot honor this request on the current system.
    Unsupported(&'static str),
    /// A target, path or launch option changed or was invalid.
    Invalid(io::Error),
    /// The selected program could not be started.
    Spawn(io::Error),
    /// Windows requires user consent. The client decides how to present the request.
    ElevationRequired,
    /// The user declined the Windows consent prompt.
    Declined,
    /// The shell accepted the launch but returned no usable process identity.
    Unconfirmed,
}

impl fmt::Display for LaunchError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Busy => out.write_str("game already running"),
            Self::Unknown(e) => write!(out, "process observation failed: {e}"),
            Self::Unsupported(reason) => out.write_str(reason),
            Self::Invalid(e) => write!(out, "invalid launch: {e}"),
            Self::Spawn(e) => write!(out, "could not start program: {e}"),
            Self::Declined => out.write_str("Windows consent was declined"),
            Self::Unconfirmed => out.write_str("launch accepted without a process identity"),
            Self::ElevationRequired => out.write_str("Windows requires elevation"),
        }
    }
}

impl std::error::Error for LaunchError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Unknown(e) | Self::Invalid(e) | Self::Spawn(e) => Some(e),
            _ => None,
        }
    }
}

/// A reusable launch request. Call [Launch::start] to validate and run it.
#[must_use = "a launch request does nothing until started"]
#[derive(Clone)]
pub struct Launch {
    target: LaunchTarget,
    route: Route,
    entry: Entry,
    args: Vec<OsString>,
    environment: Vec<(String, Option<OsString>)>,
    directory: Option<PathBuf>,
    #[cfg(windows)]
    raw: Option<OsString>,
    #[cfg(windows)]
    consent: bool,
}

pub(crate) struct Binding {
    id: String,
    tag: Option<String>,
}

impl Binding {
    pub(crate) fn id(&self) -> &str {
        &self.id
    }

    pub(crate) fn tag(&self) -> Option<&str> {
        self.tag.as_deref()
    }
}

impl fmt::Debug for Binding {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str("<private>")
    }
}

/// One start associated with a caller's dispatch ID. Only the returned session carries that ID.
#[must_use = "call start to dispatch the bound launch"]
pub struct BoundLaunch {
    request: Launch,
    binding: Binding,
}

impl BoundLaunch {
    /// Save this ID before dispatch if recovery must survive the loss of the session.
    pub fn binding(&self) -> &str {
        self.binding.id()
    }

    /// Consume the request. An uncertain outcome must be reconciled by the dispatch owner.
    pub fn start(self) -> Result<Session, LaunchError> {
        self.request.dispatch(Some(self.binding))
    }
}

impl Launch {
    /// Inspect the installation and environment before authorizing this request.
    pub fn target(&self) -> &LaunchTarget {
        &self.target
    }

    /// The program selection, including the Steam candidate for Steam starts.
    pub fn route(&self) -> &Route {
        &self.route
    }

    /// Requested entry point. Steam and custom launchers control the eventual client.
    pub fn selected_entry(&self) -> Entry {
        self.entry
    }

    /// Exact game argument tokens for direct and UMU starts. A launcher may supply its
    /// own options. A raw Windows command tail has no authoritative tokenization.
    pub fn game_arguments(&self) -> Option<&[OsString]> {
        #[cfg(windows)]
        if self.raw.is_some() {
            return None;
        }
        matches!(self.route, Route::Windows | Route::Umu(_)).then_some(&self.args)
    }

    /// Whether this request permits a Windows consent prompt.
    pub fn requests_consent(&self) -> bool {
        #[cfg(windows)]
        { self.consent && matches!(self.route, Route::Windows) }
        #[cfg(not(windows))]
        { false }
    }

    /// Bind one attempt to a fresh caller-assigned ID. The ID never enters the child command.
    pub fn bind(self, id: String) -> BoundLaunch {
        BoundLaunch { request: self, binding: Binding { id, tag: None } }
    }

    /// Carry a private attempt tag into the resulting session. Sharing the recovery ID alone
    /// then gives no evidence that a session came from this request.
    pub fn bind_tagged(self, id: String, tag: String) -> BoundLaunch {
        BoundLaunch { request: self, binding: Binding { id, tag: Some(tag) } }
    }

    /// Start a selected installation directly on Windows.
    pub fn windows(files: GameFiles) -> Self {
        Self::new(LaunchTarget::windows(files), Route::Windows)
    }

    /// Start a selected installation in an existing prefix through UMU on Linux.
    pub fn umu(files: GameFiles, prefix: Prefix, runner: Umu) -> Self {
        Self::new(LaunchTarget::proton(files, prefix), Route::Umu(runner))
    }

    /// Start a trusted launcher with its own command format. Pass every argument with [Self::arg].
    /// The caller must bind the launcher's selection to this target. Prelude cannot verify a private protocol.
    pub fn via(target: LaunchTarget, program: impl Into<PathBuf>) -> Self {
        Self::new(target, Route::Launcher { program: program.into() })
    }

    /// Choose a target and a route. The default executable is the starter.
    pub fn new(target: LaunchTarget, route: Route) -> Self {
        Self {
            target, route, entry: Entry::Starter,
            args: Vec::new(), environment: Vec::new(), directory: None,
            #[cfg(windows)]
            raw: None,
            #[cfg(windows)]
            consent: false,
        }
    }

    /// Select the direct client or wrapper. Steam chooses its own entry point.
    pub fn entry(mut self, entry: Entry) -> Self {
        self.entry = entry;
        self
    }

    /// Append one literal argument for direct Windows, UMU or a caller-selected launcher.
    pub fn arg(mut self, argument: impl Into<OsString>) -> Self {
        self.args.push(argument.into());
        self
    }

    /// Override the game root as the working directory for [Self::via]. Use an absolute directory.
    pub fn current_dir(mut self, directory: impl Into<PathBuf>) -> Self {
        self.directory = Some(directory.into());
        self
    }

    /// Set a trusted child variable for UMU or [Self::via]. UMU's prefix, build and title use typed fields.
    pub fn env(mut self, key: impl Into<String>, value: impl Into<OsString>) -> Self {
        self.environment.push((key.into(), Some(value.into())));
        self
    }

    /// Prevent UMU or a caller-selected launcher from inheriting one variable from the parent.
    pub fn env_remove(mut self, key: impl Into<String>) -> Self {
        self.environment.push((key.into(), None));
        self
    }

    /// Allow Windows to request consent if a direct start requires elevation.
    /// The shell inherits the caller's environment. Only use this with a trusted installation.
    #[cfg(windows)]
    pub fn windows_consent(mut self) -> Self {
        self.consent = true;
        self
    }

    /// Preserve a trusted native Windows command tail exactly. Cannot be combined with arg.
    #[cfg(windows)]
    pub fn windows_raw(mut self, tail: impl Into<OsString>) -> Self {
        self.raw = Some(tail.into());
        self
    }

    /// Check route, mappings and files and build a command without starting it.
    /// Use start for a fresh observation and revalidation before dispatch.
    pub fn prepare(&self) -> Result<Command, LaunchError> {
        self.validate_options()?;
        let mut command = self.command()?;
        self.apply_environment(&mut command)?;
        self.target.validate().map_err(LaunchError::Invalid)?;
        command.stdin(std::process::Stdio::null());
        Ok(command)
    }

    /// Check game activity before accessing the installation, revalidate and dispatch.
    /// The returned [Session] tracks the launcher's handoff to the client.
    pub fn start(&self) -> Result<Session, LaunchError> {
        self.dispatch(None)
    }

    fn dispatch(&self, binding: Option<Binding>) -> Result<Session, LaunchError> {
        let game = self.target.install().game();
        idle(game)?;
        let mut cmd = self.prepare()?;
        idle(game)?;
        #[cfg(windows)]
        let dispatcher = Dispatcher::spawn(
            &mut cmd,
            matches!(self.route, Route::Windows) && game.path(self.entry) == game.path(Entry::Client),
            self.requests_consent(), self.raw.as_deref(),
        )?;
        #[cfg(not(windows))]
        let dispatcher = Dispatcher::spawn(&mut cmd)?;
        Ok(Session::new(dispatcher, self.target.clone(), binding))
    }
}

fn idle(game: &Game) -> Result<(), LaunchError> {
    let snapshot = Snapshot::capture();
    match snapshot.activity(game) {
        Activity::Idle => Ok(()),
        Activity::Running => Err(LaunchError::Busy),
        _ => Err(LaunchError::Unknown(snapshot.into_error())),
    }
}
