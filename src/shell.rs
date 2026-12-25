// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

#![allow(unsafe_code)]

use std::ffi::{OsStr, OsString};
use std::io;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::os::windows::process::ExitStatusExt;
use std::path::PathBuf;
use std::process::{Child, Command, ExitStatus};
use std::ptr::null_mut;

use windows_sys::Win32::Foundation::{ERROR_CANCELLED, WAIT_OBJECT_0, WAIT_TIMEOUT};
use windows_sys::Win32::System::Com::CoTaskMemFree;
use windows_sys::Win32::System::Threading::{GetExitCodeProcess, GetProcessId, INFINITE, WaitForSingleObject};
use windows_sys::Win32::UI::Shell::{
    FOLDERID_RoamingAppData, KF_FLAG_DONT_VERIFY, SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC,
    SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, SHGetKnownFolderPath, ShellExecuteExW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

use crate::LaunchError;

/// Windows roaming application data for the current user, including folder redirection.
pub fn roaming() -> io::Result<PathBuf> {
    let mut buffer = null_mut();
    // SAFETY: the shell allocates a terminated string. Its buffer must be freed even on failure.
    unsafe {
        let hr = SHGetKnownFolderPath(&FOLDERID_RoamingAppData, KF_FLAG_DONT_VERIFY as u32, null_mut(), &mut buffer);
        let result = if hr < 0 || buffer.is_null() {
            Err(io::Error::other(format!("cannot resolve roaming data (HRESULT {hr:#x})")))
        } else {
            let mut len = 0;
            while *buffer.add(len) != 0 {
                len += 1;
            }
            Ok(PathBuf::from(OsString::from_wide(std::slice::from_raw_parts(buffer, len))))
        };
        CoTaskMemFree(buffer.cast());
        result
    }
}

#[derive(Debug)]
pub(crate) enum Dispatcher {
    Direct(Child),
    Shell { process: OwnedHandle, id: u32 },
}

impl Dispatcher {
    pub(crate) fn id(&self) -> u32 {
        match self {
            Self::Direct(child) => child.id(),
            Self::Shell { id, .. } => *id,
        }
    }

    pub(crate) fn kill(&mut self) -> io::Result<()> {
        match self {
            Self::Direct(child) => child.kill(),
            Self::Shell { .. } => Err(io::ErrorKind::Unsupported.into()),
        }
    }

    pub(crate) fn try_wait(&mut self) -> io::Result<Option<ExitStatus>> {
        match self {
            Self::Direct(child) => child.try_wait(),
            Self::Shell { process, .. } => status(process, 0),
        }
    }

    pub(crate) fn wait(&mut self) -> io::Result<ExitStatus> {
        match self {
            Self::Direct(child) => child.wait(),
            Self::Shell { process, .. } => status(process, INFINITE)?.ok_or(io::ErrorKind::TimedOut.into()),
        }
    }
}

fn status(process: &OwnedHandle, timeout: u32) -> io::Result<Option<ExitStatus>> {
    let handle = process.as_raw_handle();
    let mut code = 0;
    // SAFETY: process keeps the handle alive for both calls. A running process can also return exit code 259.
    unsafe {
        match WaitForSingleObject(handle, timeout) {
            WAIT_TIMEOUT => Ok(None),
            WAIT_OBJECT_0 if GetExitCodeProcess(handle, &mut code) != 0 => Ok(Some(ExitStatus::from_raw(code))),
            _ => Err(io::Error::last_os_error()),
        }
    }
}

fn parameters(cmd: &Command, raw: Option<&OsStr>) -> Vec<u16> {
    if let Some(tail) = raw {
        return wide(tail);
    }
    const QUOTE: u16 = b'"' as u16;
    const SLASH: u16 = b'\\' as u16;
    let mut out = Vec::new();
    for arg in cmd.get_args() {
        if !out.is_empty() {
            out.push(b' ' as u16);
        }
        out.push(QUOTE);
        let mut slashes = 0;
        for value in arg.encode_wide() {
            // Backslashes immediately before a quote need doubling, including the closing quote.
            if value == QUOTE {
                out.extend(std::iter::repeat_n(SLASH, slashes + 1));
            }
            out.push(value);
            slashes = if value == SLASH { slashes + 1 } else { 0 };
        }
        out.extend(std::iter::repeat_n(SLASH, slashes));
        out.push(QUOTE);
    }
    out.push(0);
    out
}

fn wide(text: &OsStr) -> Vec<u16> {
    text.encode_wide().chain([0]).collect()
}

pub(crate) fn start(cmd: &Command, raw: Option<&OsStr>) -> Result<Dispatcher, LaunchError> {
    let parameters = parameters(cmd, raw);
    let file = wide(cmd.get_program());
    let directory = wide(cmd.get_current_dir().unwrap().as_os_str());
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOASYNC | SEE_MASK_NOCLOSEPROCESS | SEE_MASK_FLAG_NO_UI,
        lpFile: file.as_ptr(),
        lpDirectory: directory.as_ptr(),
        lpParameters: parameters.as_ptr(),
        nShow: SW_SHOWNORMAL,
        ..Default::default()
    };
    // SAFETY: all buffers are terminated and live through the synchronous call. The handle transfers once.
    unsafe {
        if ShellExecuteExW(&mut info) == 0 {
            let error = io::Error::last_os_error();
            return Err(if error.raw_os_error() == Some(ERROR_CANCELLED as i32) {
                LaunchError::Declined
            } else {
                LaunchError::Spawn(error)
            });
        }
        if info.hProcess.is_null() {
            return Err(LaunchError::Unconfirmed);
        }
        let process = OwnedHandle::from_raw_handle(info.hProcess);
        let id = GetProcessId(process.as_raw_handle());
        if id == 0 {
            return Err(LaunchError::Unconfirmed);
        }
        Ok(Dispatcher::Shell { process, id })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shell_arguments_preserve_quotes_and_trailing_slashes() {
        let mut cmd = Command::new("Client.exe");
        cmd.args(["", "a b", "end\\", "a\"b"]);
        assert_eq!(parameters(&cmd, None), wide(OsStr::new(r#""" "a b" "end\\" "a\"b""#)));
        let tail = OsStr::new("--flag  \"unchanged\"");
        assert_eq!(parameters(&cmd, Some(tail)), wide(tail));
    }

    #[test]
    fn shell_receipt_can_wait_for_a_normal_process_without_requesting_elevation() {
        assert!(roaming().unwrap().is_absolute());
        let exe = std::env::current_exe().unwrap().canonicalize().unwrap();
        let mut cmd = Command::new(&exe);
        cmd.current_dir(exe.parent().unwrap()).args(["--list", "--exact", "no-such-test"]);
        let mut receipt = start(&cmd, None).unwrap();
        assert_ne!(receipt.id(), 0);
        assert!(receipt.wait().unwrap().success());
        assert!(receipt.try_wait().unwrap().unwrap().success());
    }
}
