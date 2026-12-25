// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

#![allow(unsafe_code)]

use std::ffi::{OsStr, OsString};
use std::io;
#[cfg(target_pointer_width = "64")]
use std::sync::OnceLock;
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

#[cfg(target_pointer_width = "64")]
mod basic;

pub(crate) fn collect(out: &mut Snapshot) -> io::Result<()> {
    #[cfg(target_pointer_width = "64")]
    if let Some(query) = query() {
        return with_fallback(out, || basic::capture(query), tool_help);
    }
    tool_help(out)
}

#[cfg(target_pointer_width = "64")]
fn with_fallback(
    out: &mut Snapshot, fast: impl FnOnce() -> io::Result<Snapshot>,
    fallback: impl FnOnce(&mut Snapshot) -> io::Result<()>,
) -> io::Result<()> {
    match fast() {
        Ok(snapshot) => {
            *out = snapshot;
            Ok(())
        }
        Err(_) => fallback(out),
    }
}

#[cfg(target_pointer_width = "64")]
type Query = unsafe extern "system" fn(u32, *mut std::ffi::c_void, u32, *mut u32) -> i32;

#[cfg(target_pointer_width = "64")]
fn query() -> Option<Query> {
    use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
    static ENTRY: OnceLock<Option<Query>> = OnceLock::new();
    *ENTRY.get_or_init(|| {
        // SAFETY: ntdll stays loaded for process lifetime. The named export has the NTAPI signature above.
        unsafe {
            let module = GetModuleHandleW(windows_sys::w!("ntdll.dll"));
            if module.is_null() {
                return None;
            }
            let entry = GetProcAddress(module, c"NtQuerySystemInformation".as_ptr().cast())?;
            Some(std::mem::transmute::<unsafe extern "system" fn() -> isize, Query>(entry))
        }
    })
}

#[cfg(target_pointer_width = "64")]
fn basic_query(query: Query, buffer: &mut [u64]) -> (u32, usize) {
    let mut used = 0;
    let size = u32::try_from(size_of_val(buffer)).expect("bounded process buffer");
    // SAFETY: exclusive aligned storage covers size bytes. The kernel writes the result length to used.
    const SYSTEM_BASIC_PROCESS_INFORMATION: u32 = 252;
    let status = unsafe { query(SYSTEM_BASIC_PROCESS_INFORMATION, buffer.as_mut_ptr().cast(), size, &mut used) };
    (status as u32, used as usize)
}

fn tool_help(out: &mut Snapshot) -> io::Result<()> {
    // SAFETY: the snapshot is owned until CloseHandle. The API fills the sized entry before each read.
    unsafe {
        let handle = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if handle == INVALID_HANDLE_VALUE {
            return Err(io::Error::last_os_error());
        }
        let mut entry = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(handle, &mut entry);
        let mut saw_self = false;
        while more != 0 {
            saw_self |= entry.th32ProcessID == std::process::id();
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
        if !saw_self {
            return Err(malformed("incomplete Tool Help snapshot"));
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
