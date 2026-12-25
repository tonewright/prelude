// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::ffi::OsString;
use std::fmt;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus};

#[cfg(windows)]
use crate::shell::Dispatcher;
#[cfg(not(windows))]
use std::process::Child as Dispatcher;

use crate::{Activity, Candidate, Entry, Game, Prefix, Snapshot, Target, invalid};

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

/// A reusable launch request. Arguments are intentionally omitted from debug output.
#[derive(Clone)]
pub struct Launch {
    target: Target,
    route: Route,
    entry: Entry,
    args: Vec<OsString>,
    #[cfg(windows)]
    raw: Option<OsString>,
    #[cfg(windows)]
    consent: bool,
}

impl Launch {
    /// Choose a target and a route. The default executable is the starter.
    pub fn new(target: Target, route: Route) -> Self {
        Self {
            target, route, entry: Entry::Starter, args: Vec::new(),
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

    /// Append a literal argument for direct Windows or UMU launches.
    pub fn arg(mut self, argument: impl Into<OsString>) -> Self {
        self.args.push(argument.into());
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
            Route::Windows => {
                if !cfg!(windows) || prefix.is_some() {
                    return Err(Unsupported("direct launch needs a native Windows target"));
                }
                let mut cmd = Command::new(&exe);
                cmd.current_dir(cwd).args(&self.args).env_remove("__COMPAT_LAYER");
                #[cfg(windows)]
                if let Some(tail) = &self.raw {
                    use std::os::windows::process::CommandExt;
                    cmd.raw_arg(tail);
                }
                cmd
            }
            Route::Steam { program, candidate } => {
                if !(cfg!(windows) && prefix.is_none() || cfg!(target_os = "linux") && prefix.is_some()) {
                    return Err(Unsupported("Steam needs a matching native Windows or Linux Proton target"));
                }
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

    /// Check game activity before accessing the installation, revalidate and dispatch.
    /// A successful start records acceptance, not proof that the game is running.
    pub fn start(&self) -> Result<Session, LaunchError> {
        let game = self.target.install().game();
        idle(game)?;
        let mut cmd = self.prepare()?;
        idle(game)?;
        #[cfg(windows)]
        let child = match cmd.spawn() {
            Ok(child) => Dispatcher::Direct(child),
            Err(e) if e.raw_os_error() == Some(740) => {
                if !self.consent || !matches!(self.route, Route::Windows) {
                    return Err(LaunchError::ElevationRequired);
                }
                crate::shell::start(&cmd, self.raw.as_deref())?
            }
            Err(e) => return Err(LaunchError::Spawn(e)),
        };
        #[cfg(not(windows))]
        let child = cmd.spawn().map_err(LaunchError::Spawn)?;
        Ok(Session {
            child: Some(child), game: game.clone(), seen_client: false, exit: None,
            direct_client: matches!(self.route, Route::Windows)
                && game.path(self.entry) == game.path(Entry::Client),
        })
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

/// A dispatch and its observed handoff. Dropping the receipt never stops the game.
#[derive(Debug)]
pub struct Session {
    child: Option<Dispatcher>,
    game: Game,
    direct_client: bool,
    seen_client: bool,
    exit: Option<ExitStatus>,
}

impl Session {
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
    /// A dispatcher that exited before any matching observation leaves an unknown outcome.
    pub fn observe(&mut self, snapshot: &Snapshot) -> Activity {
        let dispatcher = self.dispatcher_exit();
        if snapshot.client_visible(&self.game) {
            self.seen_client = true;
        }
        match snapshot.activity(&self.game) {
            Activity::Running => Activity::Running,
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
