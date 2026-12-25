// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeSet;
use std::io;

use crate::Game;

/// Observation of the game in the caller's visible process namespace.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Activity {
    /// A complete scan found no matching visible process.
    Idle,
    /// The launch request is outstanding and no matching image has been observed.
    Starting,
    /// At least one configured image is visible. This does not identify a particular install.
    Running,
    /// Observation failed or the handoff could not be confirmed.
    Unknown,
}

/// One immutable process survey reusable across all selected games.
#[derive(Debug)]
pub struct Snapshot {
    names: BTreeSet<String>,
    problem: Option<io::Error>,
}

impl Snapshot {
    /// Capture the current process names. A failed scan can never report idle.
    pub fn capture() -> Self {
        let mut result = Self::from_names([] as [&str; 0]);
        if let Err(error) = collect(&mut result) {
            result.problem = Some(error);
        }
        result
    }

    /// Use a complete list from the caller's own process monitor.
    pub fn from_names(names: impl IntoIterator<Item = impl AsRef<str>>) -> Self {
        Self { names: names.into_iter().map(|name| name.as_ref().to_lowercase()).collect(), problem: None }
    }

    /// Represent a failed monitor query.
    pub fn failed(error: io::Error) -> Self {
        Self { names: BTreeSet::new(), problem: Some(error) }
    }

    /// Why an observation could not be completed.
    pub fn problem(&self) -> Option<&io::Error> {
        self.problem.as_ref()
    }

    /// Check every configured name, conservatively across installations and prefixes.
    pub fn activity(&self, game: &Game) -> Activity {
        if game.images.iter().any(|name| self.names.contains(name)) {
            Activity::Running
        } else if self.problem.is_some() {
            Activity::Unknown
        } else {
            Activity::Idle
        }
    }

    pub(crate) fn client_visible(&self, game: &Game) -> bool {
        self.names.contains(game.client_name())
    }

    pub(crate) fn into_error(self) -> io::Error {
        self.problem.unwrap_or_else(|| io::Error::other("incomplete process survey"))
    }

    pub(crate) fn add(&mut self, name: &str) {
        self.names.insert(name.to_lowercase());
    }
}

#[cfg(windows)]
use crate::windows::collect;

#[cfg(target_os = "linux")]
fn collect(snapshot: &mut Snapshot) -> io::Result<()> {
    use std::os::unix::fs::MetadataExt;
    use std::path::Path;

    use std::io::Read;

    let owner = std::fs::metadata("/proc/self")?.uid();
    let mut args = Vec::with_capacity(1024);
    let mut name = Vec::with_capacity(32);
    let mut process = |snapshot: &mut Snapshot, dir: &Path| -> io::Result<()> {
        if dir.metadata()?.uid() != owner {
            return Ok(());
        }
        // A guest can rename its main thread. A zombie can retain comm after losing its arguments.
        args.clear();
        std::fs::File::open(dir.join("cmdline"))?.take(32768).read_to_end(&mut args)?;
        if args.is_empty() {
            return Ok(());
        }
        add_image(snapshot, &args)?;
        name.clear();
        std::fs::File::open(dir.join("comm"))?.take(256).read_to_end(&mut name)?;
        let comm = name.strip_suffix(b"\n").unwrap_or(&name);
        if let Ok(text) = std::str::from_utf8(comm) {
            snapshot.add(text);
        }
        Ok(())
    };
    for entry in std::fs::read_dir("/proc")? {
        let entry = entry?;
        if !entry.file_name().as_encoded_bytes().iter().all(u8::is_ascii_digit) {
            continue;
        }
        if let Err(e) = process(snapshot, &entry.path())
            && e.kind() != io::ErrorKind::NotFound && e.raw_os_error() != Some(3) {
            snapshot.problem = Some(e);
        }
    }
    Ok(())
}

#[cfg(target_os = "linux")]
fn add_image(snapshot: &mut Snapshot, args: &[u8]) -> io::Result<()> {
    let mut parts = args.split(|&b| b == 0);
    let name = |s: &[u8]| -> io::Result<String> {
        let base = s.rsplit(|c| matches!(c, b'/' | b'\\')).next().unwrap();
        Ok(std::str::from_utf8(base).map_err(|_| crate::malformed("invalid image name"))?.to_lowercase())
    };
    let first = name(parts.next().unwrap())?;
    if first.ends_with(".exe") {
        snapshot.names.insert(first);
    } else if first.starts_with("wine") && let Some(next) = parts.next() {
        let next = name(next)?;
        if next.ends_with(".exe") {
            snapshot.names.insert(next);
        }
    }
    Ok(())
}

#[cfg(not(any(windows, target_os = "linux")))]
fn collect(_: &mut Snapshot) -> io::Result<()> {
    Err(io::Error::from(io::ErrorKind::Unsupported))
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    #[test]
    fn wine_name_and_guest_path_match_but_unrelated_arguments_do_not() {
        let mut snapshot = Snapshot::from_names(["wine64"]);
        let game = Game::new("Wrap.exe", "bin/ShippingClient.exe").unwrap();
        add_image(&mut snapshot, b"editor\0Wrap.exe\0").unwrap();
        assert_eq!(snapshot.activity(&game), Activity::Idle);
        add_image(&mut snapshot, b"/bin/wine64\0C:\\Bin\\SHIPPINGCLIENT.EXE\0").unwrap();
        assert_eq!(snapshot.activity(&game), Activity::Running);
    }
}
