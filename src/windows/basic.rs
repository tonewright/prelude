// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::io;
use std::sync::atomic::{AtomicBool, Ordering};

use super::{Query, basic_query};
use crate::{Snapshot, malformed};

// SystemBasicProcessInformation on 64-bit Windows. The name follows three 64-bit fields.
const HEADER: usize = 48;
const LIMIT: usize = 32 * 1024 * 1024;

pub(super) fn capture(query: Query) -> io::Result<Snapshot> {
    static UNSUPPORTED: AtomicBool = AtomicBool::new(false);
    probe(&UNSUPPORTED, |buffer| basic_query(query, buffer))
}

fn probe(unsupported: &AtomicBool, mut query: impl FnMut(&mut [u64]) -> (u32, usize)) -> io::Result<Snapshot> {
    if unsupported.load(Ordering::Relaxed) {
        return Err(io::ErrorKind::Unsupported.into());
    }
    let mut size: usize = 128 * 1024;
    while size <= LIMIT {
        let mut buffer = vec![0u64; size.div_ceil(8)];
        let (status, used) = query(&mut buffer);
        match status {
            0 => return decode(&buffer, used),
            // STATUS_INFO_LENGTH_MISMATCH and STATUS_BUFFER_TOO_SMALL. The list can grow between calls.
            0xc0000004 | 0xc0000023 => size = used.max(size * 2),
            0xc0000003 => {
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
        if used - cursor < HEADER {
            return Err(invalid());
        }
        let row = &buffer[cursor / 8..];
        let stride = row[0] as u32 as usize;
        let size = if stride == 0 { used - cursor } else { stride };
        if size < HEADER || size > used - cursor || !stride.is_multiple_of(8) {
            return Err(invalid());
        }
        let length = row[4] as u16 as usize;
        let capacity = (row[4] >> 16) as u16 as usize;
        if length == 0 {
            // The idle process has no executable.
            if row[1] != 0 {
                return Err(invalid());
            }
        } else {
            // Treat the kernel's absolute pointer as an offset only. Never dereference it.
            let start = (row[5] as usize).checked_sub(base).ok_or_else(invalid)?;
            let end = start.checked_add(length).ok_or_else(invalid)?;
            if length > capacity || !length.is_multiple_of(2) || !start.is_multiple_of(2)
                || start < cursor + HEADER || end > cursor + size {
                return Err(invalid());
            }
            let units = (start..end).step_by(2).map(|pos| (buffer[pos / 8] >> (8 * (pos % 8))) as u16);
            let name = char::decode_utf16(units).collect::<Result<String, _>>().map_err(|_| invalid())?;
            if name.contains(['\0', '/', '\\']) {
                return Err(invalid());
            }
            snapshot.add(&name);
            saw_self |= row[1] == u64::from(std::process::id());
        }
        if stride == 0 {
            return if saw_self { Ok(snapshot) } else { Err(invalid()) };
        }
        cursor += stride;
    }
}

#[cfg(test)]
mod tests;
