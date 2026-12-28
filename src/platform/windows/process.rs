// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

#![allow(unsafe_code)]

use std::io;
#[cfg(target_pointer_width = "64")]
use std::sync::OnceLock;

#[cfg(target_pointer_width = "64")]
use windows_sys::Win32::Foundation::NTSTATUS;
use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_NO_MORE_FILES, INVALID_HANDLE_VALUE,
};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};

use crate::{Snapshot, malformed};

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
type Query = unsafe extern "system" fn(u32, *mut std::ffi::c_void, u32, *mut u32) -> NTSTATUS;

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
fn basic_query(query: Query, buffer: &mut [u64]) -> (NTSTATUS, usize) {
    let mut used = 0;
    let size = u32::try_from(size_of_val(buffer)).expect("bounded process buffer");
    const SYSTEM_BASIC_PROCESS_INFORMATION: u32 = 252;
    // SAFETY: exclusive aligned storage covers size bytes. The kernel writes the result length to used.
    let status = unsafe { query(SYSTEM_BASIC_PROCESS_INFORMATION, buffer.as_mut_ptr().cast(), size, &mut used) };
    (status, used as usize)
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
