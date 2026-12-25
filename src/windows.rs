// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

#![allow(unsafe_code)]

use std::ffi::{OsStr, OsString};
use std::io;
use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::ptr::null_mut;

use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_ELEVATION_REQUIRED, ERROR_FILE_NOT_FOUND, ERROR_NO_MORE_FILES, ERROR_SUCCESS, INVALID_HANDLE_VALUE,
};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_SZ, RegGetValueW};

use crate::{LaunchError, Snapshot, invalid, malformed, shell::Dispatcher};

pub(crate) fn command(exe: &Path, cwd: &Path, args: &[OsString], raw: Option<&OsStr>) -> Command {
    use std::os::windows::process::CommandExt;

    let mut cmd = Command::new(exe);
    cmd.current_dir(cwd).args(args).env_remove("__COMPAT_LAYER");
    if let Some(tail) = raw {
        cmd.raw_arg(tail);
    }
    cmd
}

pub(crate) fn spawn(cmd: &mut Command, consent: bool, raw: Option<&OsStr>) -> Result<Dispatcher, LaunchError> {
    match cmd.spawn() {
        Ok(child) => Ok(Dispatcher::Direct(child)),
        Err(e) if e.raw_os_error() == Some(ERROR_ELEVATION_REQUIRED as i32) => {
            if consent {
                crate::shell::start(cmd, raw)
            } else {
                Err(LaunchError::ElevationRequired)
            }
        }
        Err(e) => Err(LaunchError::Spawn(e)),
    }
}

pub(crate) fn collect(out: &mut Snapshot) -> io::Result<()> {
    // SAFETY: the snapshot is owned until CloseHandle. The API fills the sized entry before each read.
    unsafe {
        let handle = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if handle == INVALID_HANDLE_VALUE {
            return Err(io::Error::last_os_error());
        }
        let mut entry = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(handle, &mut entry);
        while more != 0 {
            let buf = &entry.szExeFile;
            let len = buf.iter().position(|&n| n == 0).unwrap_or(buf.len());
            out.add(&String::from_utf16_lossy(&buf[..len]));
            more = Process32NextW(handle, &mut entry);
        }
        let last = io::Error::last_os_error();
        CloseHandle(handle);
        if last.raw_os_error() != Some(ERROR_NO_MORE_FILES as i32) {
            return Err(last);
        }
    }
    Ok(())
}

pub(crate) fn registry(key: &str, name: &str) -> io::Result<Option<PathBuf>> {
    if key.contains('\0') || name.contains('\0') {
        return Err(invalid("unexpected null in registry key"));
    }
    let key: Vec<u16> = key.encode_utf16().chain([0]).collect();
    let name: Vec<u16> = name.encode_utf16().chain([0]).collect();
    let mut buf = vec![0u16; 32768];
    let mut bytes = (buf.len() * 2) as u32;
    // SAFETY: both input strings are terminated. The output capacity is passed in bytes.
    let code = unsafe {
        RegGetValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), RRF_RT_REG_SZ,
                     null_mut(), buf.as_mut_ptr().cast(), &mut bytes)
    };
    match code {
        ERROR_FILE_NOT_FOUND => Ok(None),
        ERROR_SUCCESS => {
            let end = buf.iter().position(|&v| v == 0).ok_or_else(|| malformed("unterminated registry path"))?;
            let path = PathBuf::from(OsString::from_wide(&buf[..end]));
            if !path.is_absolute() {
                return Err(malformed("expected an absolute registry path"));
            }
            Ok(Some(path))
        }
        other => Err(io::Error::from_raw_os_error(other as i32)),
    }
}
