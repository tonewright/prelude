// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::io::{self, Read};
use std::path::Path;

use crate::malformed;

const LIMIT: usize = 2 * 1024 * 1024;

pub(super) fn read(path: &Path) -> io::Result<String> {
    // Opening a FIFO can block indefinitely before we can examine the handle.
    if !path.metadata()?.is_file() {
        return Err(malformed("expected a manifest file"));
    }
    let file = std::fs::File::open(path)?;
    if !file.metadata()?.is_file() {
        return Err(malformed("expected a manifest file"));
    }
    let mut text = String::new();
    file.take(LIMIT as u64 + 1).read_to_string(&mut text)?;
    if text.len() > LIMIT || text.contains('\0') {
        return Err(malformed("invalid or oversized manifest"));
    }
    Ok(text)
}
