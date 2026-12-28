// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::io;
use std::sync::atomic::{AtomicBool, Ordering};

use windows_sys::Win32::Foundation::{
    NTSTATUS, STATUS_BUFFER_TOO_SMALL, STATUS_INFO_LENGTH_MISMATCH, STATUS_INVALID_INFO_CLASS, STATUS_SUCCESS,
};

use super::{Query, basic_query};
use crate::{Snapshot, malformed};

const INITIAL_BUFFER_BYTES: usize = 128 * 1024;
const MAX_BUFFER_BYTES: usize = 32 * 1024 * 1024;
const WORD_BYTES: usize = size_of::<u64>();

// SystemBasicProcessInformation uses six 64-bit words per header. The parent PID
// and sequence number sit between the PID and the two words of the UNICODE_STRING.
const PID: usize = 1;
const NAME_LENGTHS: usize = 4;
const NAME_POINTER: usize = 5;
const HEADER_BYTES: usize = (NAME_POINTER + 1) * WORD_BYTES;

pub(super) fn capture(query: Query) -> io::Result<Snapshot> {
    static UNSUPPORTED: AtomicBool = AtomicBool::new(false);
    probe(&UNSUPPORTED, |buffer| basic_query(query, buffer))
}

fn probe(
    unsupported: &AtomicBool, mut query: impl FnMut(&mut [u64]) -> (NTSTATUS, usize),
) -> io::Result<Snapshot> {
    if unsupported.load(Ordering::Relaxed) {
        return Err(io::ErrorKind::Unsupported.into());
    }
    let mut size = INITIAL_BUFFER_BYTES;
    while size <= MAX_BUFFER_BYTES {
        let mut buffer = vec![0u64; size.div_ceil(WORD_BYTES)];
        let (status, used) = query(&mut buffer);
        match status {
            STATUS_SUCCESS => return decode(&buffer, used),
            // The list can grow between calls.
            STATUS_INFO_LENGTH_MISMATCH | STATUS_BUFFER_TOO_SMALL => size = used.max(size * 2),
            STATUS_INVALID_INFO_CLASS => {
                unsupported.store(true, Ordering::Relaxed);
                return Err(io::ErrorKind::Unsupported.into());
            }
            _ => break,
        }
    }
    Err(malformed("basic process information unavailable"))
}

fn decode(buffer: &[u64], used: usize) -> io::Result<Snapshot> {
    let invalid = || malformed("invalid process information");
    if used > size_of_val(buffer) {
        return Err(invalid());
    }
    let base = buffer.as_ptr().addr();
    let mut cursor = 0;
    let mut snapshot = Snapshot::from_names([] as [&str; 0]);
    let mut saw_self = false;
    loop {
        if used - cursor < HEADER_BYTES {
            return Err(invalid());
        }
        let row = &buffer[cursor / WORD_BYTES..];
        let stride = row[0] as u32 as usize;
        let size = if stride == 0 { used - cursor } else { stride };
        if size < HEADER_BYTES || size > used - cursor || !stride.is_multiple_of(WORD_BYTES) {
            return Err(invalid());
        }
        // UNICODE_STRING stores length and capacity as adjacent 16-bit byte counts.
        let length = row[NAME_LENGTHS] as u16 as usize;
        let capacity = (row[NAME_LENGTHS] >> u16::BITS) as u16 as usize;
        if length == 0 {
            // The idle process has no executable.
            if row[PID] != 0 {
                return Err(invalid());
            }
        } else {
            // Treat the kernel's absolute pointer as an offset only. Never dereference it.
            let start = (row[NAME_POINTER] as usize).checked_sub(base).ok_or_else(invalid)?;
            let end = start.checked_add(length).ok_or_else(invalid)?;
            if length > capacity || !length.is_multiple_of(2) || !start.is_multiple_of(2)
                || start < cursor + HEADER_BYTES || end > cursor + size {
                return Err(invalid());
            }
            let units = (start..end).step_by(2).map(|pos| {
                let shift = (pos % WORD_BYTES) * u8::BITS as usize;
                (buffer[pos / WORD_BYTES] >> shift) as u16
            });
            let name = char::decode_utf16(units).collect::<Result<String, _>>().map_err(|_| invalid())?;
            if name.contains(['\0', '/', '\\']) {
                return Err(invalid());
            }
            snapshot.add(&name);
            saw_self |= row[PID] == u64::from(std::process::id());
        }
        if stride == 0 {
            return if saw_self { Ok(snapshot) } else { Err(invalid()) };
        }
        cursor += stride;
    }
}

#[cfg(test)]
mod tests;
