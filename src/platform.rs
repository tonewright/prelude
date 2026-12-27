// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Manage the owned process and its handle separately from client sightings.

use std::io;
use std::process::{Command, ExitStatus};

use crate::LaunchError;

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::roaming;
#[cfg(windows)]
pub(crate) use windows::{collect, command, registry};
#[cfg(windows)]
use windows::Process;
#[cfg(not(windows))]
use std::process::Child as Process;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub(crate) use linux::collect;

#[cfg(not(any(windows, target_os = "linux")))]
pub(crate) fn collect(_: &mut crate::Snapshot) -> io::Result<()> {
    Err(io::Error::from(io::ErrorKind::Unsupported))
}

#[derive(Clone, Copy)]
pub(crate) enum DispatcherState {
    External,
    Launcher { running: bool },
    Client { running: Option<bool> },
}

#[derive(Debug)]
pub(crate) struct Dispatcher {
    process: Option<Process>,
    direct_client: bool,
    exit: Option<ExitStatus>,
}

impl Dispatcher {
    #[cfg(windows)]
    pub(crate) fn spawn(
        command: &mut Command, client: bool, consent: bool, raw: Option<&std::ffi::OsStr>,
    ) -> Result<Self, LaunchError> {
        let process = windows::spawn(command, consent, raw)?;
        let direct_client = client && matches!(process, Process::Direct(_));
        Ok(Self { process: Some(process), direct_client, exit: None })
    }

    #[cfg(not(windows))]
    pub(crate) fn spawn(command: &mut Command) -> Result<Self, LaunchError> {
        let process = command.spawn().map_err(LaunchError::Spawn)?;
        Ok(Self { process: Some(process), direct_client: false, exit: None })
    }

    fn process(&mut self) -> &mut Process {
        self.process.as_mut().expect("only Drop takes the process")
    }

    pub(crate) fn id(&self) -> u32 {
        self.process.as_ref().expect("only Drop takes the process").id()
    }

    pub(crate) fn try_wait(&mut self) -> io::Result<Option<ExitStatus>> {
        if self.exit.is_none() {
            self.exit = self.process().try_wait()?;
        }
        Ok(self.exit)
    }

    pub(crate) fn wait(&mut self) -> io::Result<ExitStatus> {
        if let Some(exit) = self.exit {
            return Ok(exit);
        }
        let exit = self.process().wait()?;
        self.exit = Some(exit);
        Ok(exit)
    }

    pub(crate) fn terminate_client(&mut self) -> io::Result<()> {
        if !self.direct_client {
            return Err(io::Error::new(io::ErrorKind::Unsupported, "no direct client handle"));
        }
        self.process().kill()
    }

    pub(crate) fn state(&mut self) -> DispatcherState {
        let running = self.try_wait().ok().map(|exit| exit.is_none());
        if self.direct_client {
            DispatcherState::Client { running }
        } else {
            DispatcherState::Launcher { running: running == Some(true) }
        }
    }
}

#[cfg(unix)]
impl Drop for Dispatcher {
    fn drop(&mut self) {
        if let Some(mut child) = self.process.take()
            && self.exit.is_none() && matches!(child.try_wait(), Ok(None)) {
            let _ = std::thread::Builder::new().name("prelude-wait".into()).spawn(move || {
                let _ = child.wait();
            });
        }
    }
}
