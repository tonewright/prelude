// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::ffi::{OsStr, OsString};
use std::path::Path;
use std::process::Command;

use windows_sys::Win32::Foundation::ERROR_ELEVATION_REQUIRED;

use crate::LaunchError;

mod process;
mod registry;
mod shell;

pub(crate) use process::collect;
pub(crate) use registry::registry;
pub(crate) use shell::Process;
pub use shell::roaming;

pub(crate) fn command(exe: &Path, cwd: &Path, args: &[OsString], raw: Option<&OsStr>) -> Command {
    use std::os::windows::process::CommandExt;

    let mut cmd = Command::new(exe);
    cmd.current_dir(cwd).args(args).env_remove("__COMPAT_LAYER");
    if let Some(tail) = raw {
        cmd.raw_arg(tail);
    }
    cmd
}

pub(crate) fn spawn(cmd: &mut Command, consent: bool, raw: Option<&OsStr>) -> Result<Process, LaunchError> {
    match cmd.spawn() {
        Ok(child) => Ok(Process::Direct(child)),
        Err(e) if e.raw_os_error() == Some(ERROR_ELEVATION_REQUIRED as i32) => {
            if consent {
                shell::start(cmd, raw)
            } else {
                Err(LaunchError::ElevationRequired)
            }
        }
        Err(e) => Err(LaunchError::Spawn(e)),
    }
}
