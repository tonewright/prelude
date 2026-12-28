// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

#![allow(unsafe_code)]

use std::io;
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;
use std::{ffi::OsString, ptr::null_mut};

use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_SZ, RegGetValueW};

use crate::{invalid, malformed};

// UTF-16 code units, including the terminating NUL.
const MAX_REGISTRY_PATH_UNITS: usize = 32_768;

pub(crate) fn registry(key: &str, name: &str) -> io::Result<Option<PathBuf>> {
    if key.contains('\0') || name.contains('\0') {
        return Err(invalid("unexpected null in registry key"));
    }
    let key: Vec<u16> = key.encode_utf16().chain([0]).collect();
    let name: Vec<u16> = name.encode_utf16().chain([0]).collect();
    let mut buf = vec![0u16; MAX_REGISTRY_PATH_UNITS];
    let mut bytes = size_of_val(buf.as_slice()) as u32;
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
