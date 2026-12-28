// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Windows path components shared by manifests, guest paths and executable descriptions.

use std::{io, path::PathBuf};

use crate::invalid;

pub(crate) fn component(s: &str) -> bool {
    if s.is_empty() || s.ends_with(['.', ' ']) || s.chars().any(|c| c.is_control() || r#"<>:"/\|?*"#.contains(c)) {
        return false;
    }
    let stem = s.split('.').next().unwrap().trim_end();
    if ["AUX", "NUL", "PRN", "CON", "CONIN$", "CONOUT$"].iter().any(|name| stem.eq_ignore_ascii_case(name)) {
        return false;
    }
    let port = stem.split_at_checked(3).and_then(|(name, number)| {
        (name.eq_ignore_ascii_case("COM") || name.eq_ignore_ascii_case("LPT")).then_some(number)
    });
    // Windows also treats superscript 1, 2 and 3 as digits in COM and LPT device names.
    !matches!(port, Some("1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"))
}

pub(crate) fn executable(s: &str) -> io::Result<PathBuf> {
    let path = PathBuf::from(s.replace('\\', "/"));
    if !s.split(['/', '\\']).all(component) || !path.extension().is_some_and(|x| x.eq_ignore_ascii_case("exe")) {
        return Err(invalid("expected a relative Windows .exe path with normal components"));
    }
    Ok(path)
}
