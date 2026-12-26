// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::ffi::OsString;
use std::fmt;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

#[cfg(windows)]
use crate::shell::Dispatcher;

use crate::{Activity, Candidate, Entry, Game, Install, Prefix, Session, Snapshot, Target, invalid};

/// A caller-selected UMU installation and Proton distribution.
#[derive(Clone, Debug)]
pub struct Umu {
    program: PathBuf,
    distribution: PathBuf,
    game_id: Option<String>,
    store: Option<String>,
}

impl Umu {
    /// Use the absolute path of umu-run and an installed Proton directory.
    pub fn new(program: impl Into<PathBuf>, distribution: impl Into<PathBuf>) -> Self {
        Self { program: program.into(), distribution: distribution.into(), game_id: None, store: None }
    }

    /// Set UMU's game identity for title-specific fixes.
    pub fn game_id(mut self, id: impl Into<String>) -> Self {
        self.game_id = Some(id.into());
        self
    }

    /// Set UMU's storefront identifier.
    pub fn store(mut self, name: impl Into<String>) -> Self {
        self.store = Some(name.into());
        self
    }
}

/// Who starts the game. Store discovery does not dictate this choice.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub enum Route {
    /// Start a Windows executable directly.
    Windows,
    /// Ask an existing Steam installation to launch the given app.
    Steam {
        /// Absolute path of the trusted Steam client.
        program: PathBuf,
        /// A matching Steam manifest. Its ID, root and default prefix are checked again at launch.
        candidate: Candidate,
    },
    /// Use the selected prefix and runner through UMU on Linux.
    Umu(Umu),
    /// Ask a trusted launcher using the caller's exact arguments. No game path is appended.
    Launcher {
        /// Absolute path of the launcher program.
        program: PathBuf,
    },
    /// Another program owns startup. Observation remains available.
    External,
}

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
    target: Target,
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

/// One start associated with a caller's dispatch ID. Only the returned session carries that ID.
#[must_use = "call start to dispatch the bound launch"]
pub struct BoundLaunch {
    request: Launch,
    binding: crate::session::Binding,
}

impl BoundLaunch {
    /// Save this ID before dispatch if recovery must survive the loss of the session.
    pub fn binding(&self) -> &str {
        &self.binding.id
    }

    /// Consume the request. An uncertain outcome must be reconciled by the dispatch owner.
    pub fn start(self) -> Result<Session, LaunchError> {
        let mut session = self.request.start()?;
        session.binding = Some(self.binding);
        Ok(session)
    }
}

impl Launch {
    /// Inspect the installation and environment before authorizing this request.
    pub fn target(&self) -> &Target {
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
        BoundLaunch { request: self, binding: crate::session::Binding { id, tag: None } }
    }

    /// Carry a private attempt tag into the resulting session. Sharing the recovery ID alone
    /// then gives no evidence that a session came from this request.
    pub fn bind_tagged(self, id: String, tag: String) -> BoundLaunch {
        BoundLaunch { request: self, binding: crate::session::Binding { id, tag: Some(tag) } }
    }

    /// Start a selected installation directly on Windows.
    pub fn windows(install: Install) -> Self {
        Self::new(Target::windows(install), Route::Windows)
    }

    /// Start a selected installation in an existing prefix through UMU on Linux.
    pub fn umu(install: Install, prefix: Prefix, runner: Umu) -> Self {
        Self::new(Target::proton(install, prefix), Route::Umu(runner))
    }

    /// Start a trusted launcher with its own command format. Pass every argument with [Self::arg].
    /// The caller must bind the launcher's selection to this target. Prelude cannot verify a private protocol.
    pub fn via(target: Target, program: impl Into<PathBuf>) -> Self {
        Self::new(target, Route::Launcher { program: program.into() })
    }

    /// Choose a target and a route. The default executable is the starter.
    pub fn new(target: Target, route: Route) -> Self {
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
        use LaunchError::{Invalid, Unsupported};
        let prefix = self.target.prefix();
        let install = self.target.install();
        let exe = install.executable(self.entry);
        let cwd = match self.entry {
            Entry::Starter => install.root(),
            Entry::Client => exe.parent().unwrap(),
        };
        if self.directory.is_some() && !matches!(self.route, Route::Launcher { .. }) {
            return Err(Unsupported("only a custom launcher can override its working directory"));
        }
        if self.args.iter().any(|a| a.as_encoded_bytes().contains(&0)) {
            return Err(Invalid(invalid("argument contains a null")));
        }
        #[cfg(windows)]
        if let Some(tail) = &self.raw
            && (!matches!(self.route, Route::Windows) || !self.args.is_empty() || tail.as_encoded_bytes().contains(&0)) {
            return Err(Invalid(invalid("raw arguments require a direct Windows start without other arguments")));
        }
        let mut command = match &self.route {
            Route::External => return Err(Unsupported("launch is managed externally")),
            #[cfg(windows)]
            Route::Windows if prefix.is_none() => {
                crate::windows::command(&exe, cwd, &self.args, self.raw.as_deref())
            }
            Route::Windows => return Err(Unsupported("direct launch needs a native Windows target")),
            Route::Steam { .. } | Route::Launcher { .. }
                if !(cfg!(windows) && prefix.is_none() || cfg!(target_os = "linux") && prefix.is_some()) => {
                return Err(Unsupported("launcher needs a matching native Windows or Linux Proton target"));
            }
            Route::Launcher { program } => {
                if self.entry != Entry::Starter {
                    return Err(Unsupported("pass the chosen executable through the launcher's own arguments"));
                }
                let dir = self.directory.as_deref().unwrap_or(install.root());
                if !dir.is_absolute() || !dir.is_dir() {
                    return Err(Invalid(invalid("expected an absolute launcher working directory")));
                }
                let mut cmd = trusted_program(program).map_err(Invalid)?;
                cmd.current_dir(dir).args(&self.args);
                cmd
            }
            Route::Steam { program, candidate } => {
                if self.entry != Entry::Starter || !self.args.is_empty() {
                    return Err(Unsupported("Steam controls its own entry and launch options"));
                }
                candidate.verify(&self.target).map_err(Invalid)?;
                let mut cmd = trusted_program(program).map_err(Invalid)?;
                cmd.arg("-applaunch").arg(candidate.app_id().to_string());
                cmd
            }
            Route::Umu(umu) => {
                let Some(prefix) = prefix.filter(|_| cfg!(target_os = "linux")) else {
                    return Err(Unsupported("UMU needs Linux and an existing Proton prefix"));
                };
                if !umu.distribution.is_absolute() || !umu.distribution.join("proton").is_file() {
                    return Err(Invalid(invalid("expected an absolute Proton distribution containing proton")));
                }
                let mut cmd = trusted_program(&umu.program).map_err(Invalid)?;
                cmd.current_dir(cwd).env("WINEPREFIX", prefix.root()).env("PROTONPATH", &umu.distribution);
                optional(&mut cmd, "GAMEID", umu.game_id.as_deref()).map_err(Invalid)?;
                optional(&mut cmd, "STORE", umu.store.as_deref()).map_err(Invalid)?;
                cmd.arg(&exe).args(&self.args);
                cmd
            }
        };
        self.apply_environment(&mut command)?;
        install.validate().map_err(Invalid)?;
        if let Some(prefix) = prefix {
            if &Prefix::open(prefix.root()).map_err(Invalid)? != prefix {
                return Err(Invalid(invalid("prefix mappings changed, select the target again")));
            }
            prefix.guest(&exe).map_err(Invalid)?;
        }
        command.stdin(std::process::Stdio::null());
        Ok(command)
    }

    fn apply_environment(&self, command: &mut Command) -> Result<(), LaunchError> {
        // Windows treats keys case-insensitively. Apply changes in caller order on both platforms.
        for (key, value) in &self.environment {
            match self.route {
                Route::Umu(_) if matches!(key.as_str(), "WINEPREFIX" | "PROTONPATH" | "GAMEID" | "STORE") => {
                    return Err(LaunchError::Invalid(invalid("use the selected prefix and UMU fields")));
                }
                Route::Umu(_) | Route::Launcher { .. } => {}
                _ => return Err(LaunchError::Unsupported("child variables require UMU or a custom launcher")),
            }
            if key.is_empty() || key.contains(['=', '\0'])
                || value.as_ref().is_some_and(|s| s.as_encoded_bytes().contains(&0)) {
                return Err(LaunchError::Invalid(invalid("invalid child environment variable")));
            }
            match value {
                Some(value) => command.env(key, value),
                None => command.env_remove(key),
            };
        }
        Ok(())
    }

    /// Check game activity before accessing the installation, revalidate and dispatch.
    /// The returned [Session] tracks the launcher's handoff to the client.
    pub fn start(&self) -> Result<Session, LaunchError> {
        let game = self.target.install().game();
        idle(game)?;
        let mut cmd = self.prepare()?;
        idle(game)?;
        #[cfg(windows)]
        let child = crate::windows::spawn(
            &mut cmd, self.requests_consent(), self.raw.as_deref(),
        )?;
        #[cfg(not(windows))]
        let child = cmd.spawn().map_err(LaunchError::Spawn)?;
        #[cfg(windows)]
        let direct_client = matches!(&child, Dispatcher::Direct(_))
            && matches!(self.route, Route::Windows) && game.path(self.entry) == game.path(Entry::Client);
        #[cfg(not(windows))]
        let direct_client = false;
        Ok(Session::new(child, self.target.clone(), direct_client))
    }
}

fn trusted_program(path: &Path) -> io::Result<Command> {
    if !path.is_absolute() || !path.metadata()?.is_file() {
        return Err(invalid("expected an absolute launcher executable"));
    }
    if cfg!(windows) && !path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("exe")) {
        return Err(invalid("Windows launcher must be an executable"));
    }
    Ok(Command::new(path))
}

fn optional(command: &mut Command, key: &str, value: Option<&str>) -> io::Result<()> {
    match value {
        Some(s) if s.is_empty() || s.contains('\0') => return Err(invalid("invalid UMU identifier")),
        Some(s) => command.env(key, s),
        None => command.env_remove(key),
    };
    Ok(())
}

fn idle(game: &Game) -> Result<(), LaunchError> {
    let snapshot = Snapshot::capture();
    match snapshot.activity(game) {
        Activity::Idle => Ok(()),
        Activity::Running => Err(LaunchError::Busy),
        _ => Err(LaunchError::Unknown(snapshot.into_error())),
    }
}
