// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Translate route-specific options into an inspectable command.

use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

use super::{Launch, LaunchError};
use crate::{Candidate, Entry, LaunchTarget, Prefix, invalid};
use LaunchError::{Invalid, Unsupported};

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

impl Candidate {
    /// Build a Steam request using the default prefix on Linux. Preparation refuses nested matches.
    pub fn launch(&self, program: impl Into<PathBuf>) -> io::Result<Launch> {
        let target = if cfg!(windows) { LaunchTarget::windows(self.install().clone()) } else { self.proton()? };
        let route = Route::Steam { program: program.into(), candidate: self.clone() };
        Ok(Launch::new(target, route))
    }
}

impl Launch {
    pub(super) fn validate_options(&self) -> Result<(), LaunchError> {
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
        Ok(())
    }

    pub(super) fn command(&self) -> Result<Command, LaunchError> {
        let prefix = self.target.prefix();
        match &self.route {
            Route::External => Err(Unsupported("launch is managed externally")),
            #[cfg(windows)]
            Route::Windows if prefix.is_none() => {
                let exe = self.target.install().executable(self.entry);
                Ok(crate::platform::command(&exe, self.working_dir(&exe), &self.args, self.raw.as_deref()))
            }
            Route::Windows => Err(Unsupported("direct launch needs a native Windows target")),
            Route::Steam { .. } | Route::Launcher { .. }
                if !(cfg!(windows) && prefix.is_none() || cfg!(target_os = "linux") && prefix.is_some()) => {
                Err(Unsupported("launcher needs a matching native Windows or Linux Proton target"))
            }
            Route::Launcher { program } => self.custom_command(program),
            Route::Steam { program, candidate } => self.steam_command(program, candidate),
            Route::Umu(umu) => {
                let Some(prefix) = prefix.filter(|_| cfg!(target_os = "linux")) else {
                    return Err(Unsupported("UMU needs Linux and an existing Proton prefix"));
                };
                umu.command(self, prefix).map_err(Invalid)
            }
        }
    }

    fn working_dir<'a>(&'a self, executable: &'a Path) -> &'a Path {
        match self.entry {
            Entry::Starter => self.target.install().root(),
            Entry::Client => executable.parent().expect("installation paths are absolute"),
        }
    }

    fn custom_command(&self, program: &Path) -> Result<Command, LaunchError> {
        if self.entry != Entry::Starter {
            return Err(Unsupported("pass the chosen executable through the launcher's own arguments"));
        }
        let dir = self.directory.as_deref().unwrap_or_else(|| self.target.install().root());
        if !dir.is_absolute() || !dir.is_dir() {
            return Err(Invalid(invalid("expected an absolute launcher working directory")));
        }
        let mut cmd = trusted_program(program).map_err(Invalid)?;
        cmd.current_dir(dir).args(&self.args);
        Ok(cmd)
    }

    fn steam_command(&self, program: &Path, candidate: &Candidate) -> Result<Command, LaunchError> {
        if self.entry != Entry::Starter || !self.args.is_empty() {
            return Err(Unsupported("Steam controls its own entry and launch options"));
        }
        if candidate.is_nested() {
            return Err(Unsupported("Steam cannot select a nested installation by app ID"));
        }
        candidate.verify(&self.target).map_err(Invalid)?;
        let mut cmd = trusted_program(program).map_err(Invalid)?;
        cmd.arg("-applaunch").arg(candidate.app_id().to_string());
        Ok(cmd)
    }

    pub(super) fn apply_environment(&self, command: &mut Command) -> Result<(), LaunchError> {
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
}

impl Umu {
    fn command(&self, launch: &Launch, prefix: &Prefix) -> io::Result<Command> {
        if !self.distribution.is_absolute() || !self.distribution.join("proton").is_file() {
            return Err(invalid("expected an absolute Proton distribution containing proton"));
        }
        let exe = launch.target.install().executable(launch.entry);
        let mut cmd = trusted_program(&self.program)?;
        cmd.current_dir(launch.working_dir(&exe)).env("WINEPREFIX", prefix.root()).env("PROTONPATH", &self.distribution);
        optional(&mut cmd, "GAMEID", self.game_id.as_deref())?;
        optional(&mut cmd, "STORE", self.store.as_deref())?;
        cmd.arg(exe).args(&launch.args);
        Ok(cmd)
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
