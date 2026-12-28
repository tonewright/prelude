// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::io::{self, Read};
use std::os::unix::fs::MetadataExt;
use std::path::Path;

use crate::{Snapshot, malformed};

// A process can exit between listing its PID and reading its files.
const ESRCH: i32 = 3;
const READ_CHUNK_BYTES: usize = 512;
const MAX_CMDLINE_BYTES: usize = 32 * 1024;
// Bound the thread label read separately from the executable arguments.
const MAX_COMM_BYTES: u64 = 256;

pub(crate) fn collect(snapshot: &mut Snapshot) -> io::Result<()> {
    let owner = std::fs::metadata("/proc/self")?.uid();
    let mut args = Vec::with_capacity(READ_CHUNK_BYTES);
    let mut name = Vec::with_capacity(32);
    let mut process = |snapshot: &mut Snapshot, dir: &Path| -> io::Result<()> {
        if dir.metadata()?.uid() != owner {
            return Ok(());
        }
        // A guest can rename its main thread. A zombie can retain comm after losing its arguments.
        let mut input = std::fs::File::open(dir.join("cmdline"))?;
        let image = add_image(snapshot, &mut input, &mut args);
        if matches!(image, Ok(false)) {
            return Ok(());
        }
        name.clear();
        std::fs::File::open(dir.join("comm"))?.take(MAX_COMM_BYTES).read_to_end(&mut name)?;
        let comm = name.strip_suffix(b"\n").unwrap_or(&name);
        if let Ok(text) = std::str::from_utf8(comm) {
            // Thread labels can be truncated or renamed to match a different executable.
            snapshot.add_busy(text);
        }
        image.map(|_| ())
    };
    let mut result = Ok(());
    for entry in std::fs::read_dir("/proc")? {
        let entry = entry?;
        if !entry.file_name().as_encoded_bytes().iter().all(u8::is_ascii_digit) {
            continue;
        }
        if let Err(e) = process(snapshot, &entry.path())
            && e.kind() != io::ErrorKind::NotFound && e.raw_os_error() != Some(ESRCH) {
            result = Err(e);
        }
    }
    result
}

fn add_image(snapshot: &mut Snapshot, mut input: impl Read, arg: &mut Vec<u8>) -> io::Result<bool> {
    let mut loader = false;
    let mut block = [0; READ_CHUNK_BYTES];
    let mut remaining = MAX_CMDLINE_BYTES;
    arg.clear();
    loop {
        if remaining == 0 {
            return Err(malformed("process image exceeds the command line limit"));
        }
        let chunk = remaining.min(block.len());
        let count = input.read(&mut block[..chunk])?;
        if count == 0 {
            if !arg.is_empty() {
                record(snapshot, arg);
            }
            return Ok(loader || !arg.is_empty());
        }
        remaining -= count;
        for part in block[..count].split_inclusive(|&byte| byte == 0) {
            let Some(bytes) = part.strip_suffix(&[0]) else {
                arg.extend_from_slice(part);
                continue;
            };
            arg.extend_from_slice(bytes);
            if loader || !is_wine(basename(arg)) {
                record(snapshot, arg);
                return Ok(true);
            }
            loader = true;
            arg.clear();
        }
    }
}

fn basename(arg: &[u8]) -> &[u8] {
    arg.rsplit(|c| matches!(c, b'/' | b'\\')).next().unwrap()
}

fn is_wine(name: &[u8]) -> bool {
    ["wine", "wine64", "wine-preloader", "wine64-preloader"].iter()
        .any(|loader| name.eq_ignore_ascii_case(loader.as_bytes()))
}

fn record(snapshot: &mut Snapshot, arg: &[u8]) {
    let name = basename(arg);
    if name.len() >= 4 && name[name.len() - 4..].eq_ignore_ascii_case(b".exe")
        && let Ok(text) = std::str::from_utf8(name) {
        snapshot.add(text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Activity, Game};

    #[test]
    fn shortened_thread_names_keep_the_game_busy_without_confirming_a_client() {
        let game = Game::single("PLProbe0123.exe").unwrap();
        let mut snapshot = Snapshot::from_names([] as [&str; 0]);
        snapshot.add_busy("plprobe0123.exe");
        assert_eq!(snapshot.activity(&game), Activity::Running);
        assert_eq!(snapshot.activity_for_names(&["PLProbe0123.exe"]), Activity::Running);
        assert!(!snapshot.for_game(&game).1);
        let args = b"wine64\0C:\\Bin\\PLProbe0123.exe\0";
        add_image(&mut snapshot, &args[..], &mut Vec::new()).unwrap();
        assert!(snapshot.for_game(&game).1);
        snapshot.add_busy("plprobe0123.exe");
        assert!(snapshot.for_game(&game).1);
    }

    #[test]
    fn a_renamed_wrapper_thread_cannot_confirm_a_short_client_name() {
        let game = Game::new("Wrap.exe", "Bin/Play.exe").unwrap();
        let mut snapshot = Snapshot::from_names([] as [&str; 0]);
        record(&mut snapshot, b"C:\\Wrap.exe");
        snapshot.add_busy("Play.exe");
        let mut handoff = crate::Handoff::new();
        assert_eq!(handoff.observe(&game, &snapshot), Activity::Running);
        assert!(!handoff.seen_client());
        assert_eq!(handoff.observe(&game, &Snapshot::from_names(["Other"])), Activity::Unknown);
    }

    #[test]
    fn wine_name_and_guest_path_match_but_unrelated_arguments_do_not() {
        let mut snapshot = Snapshot::from_names(["wine64"]);
        let game = Game::new("Wrap.exe", "bin/ShippingClient.exe").unwrap();
        let mut arg = Vec::new();
        for args in [b"editor\xff\0Wrap.exe\0".as_slice(), b"wineglass\0Wrap.exe\0"] {
            assert!(add_image(&mut snapshot, args, &mut arg).unwrap());
        }
        assert_eq!(snapshot.activity(&game), Activity::Idle);
        let args = b"/bin/wine64\0C:\\Bin\\SHIPPINGCLIENT.EXE\0";
        add_image(&mut snapshot, &args[..], &mut arg).unwrap();
        assert_eq!(snapshot.activity(&game), Activity::Running);
    }

    #[test]
    fn only_a_truncated_image_makes_the_scan_incomplete() {
        let mut snapshot = Snapshot::from_names(["other"]);
        let mut arg = Vec::new();
        let mut long = b"wine\0".to_vec();
        long.resize(MAX_CMDLINE_BYTES, b'a');
        assert!(add_image(&mut snapshot, &long[..], &mut arg).is_err());
        // Split the executable name across two reads and leave the long tail unread.
        let start = READ_CHUNK_BYTES - 2;
        long.splice(start..start, *b"/Title.exe\0");
        let mut input = long.as_slice();
        assert!(add_image(&mut snapshot, &mut input, &mut arg).unwrap());
        assert!(long.len() - input.len() <= 2 * READ_CHUNK_BYTES);
        let game = Game::new("Title.exe", "Title.exe").unwrap();
        assert_eq!(snapshot.activity(&game), Activity::Running);
        assert!(!add_image(&mut snapshot, io::empty(), &mut arg).unwrap());
    }
}
