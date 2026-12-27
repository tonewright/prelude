// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::io;
use std::path::{Path, PathBuf};

use super::{Located, Problem, Search, manifest, missing_layout};
use crate::{Game, GameFiles, paths::component, platform::registry};

/// Look up a validated absolute installation path recorded by HoYoPlay for a publisher and title.
pub fn hoyoplay(publisher: &str, id: &str) -> io::Result<Option<PathBuf>> {
    if !component(publisher) || !component(id) {
        return Err(crate::invalid("expected single registry key components"));
    }
    registry(&format!(r"Software\{publisher}\HYP\1_0\{id}"), "GameInstallPath")
}

/// Read a single Epic .item manifest. Validate the returned candidate with Game::at.
pub fn epic(file: &Path) -> io::Result<PathBuf> {
    path_field(file, "InstallLocation")
}

/// Read a KRLauncher game record. The result can be a parent of the actual installation.
pub fn kuro(file: &Path) -> io::Result<PathBuf> {
    path_field(file, "path")
}

fn path_field(file: &Path, key: &str) -> io::Result<PathBuf> {
    let text = manifest::read(file)?;
    let mut input = serde_json::Deserializer::from_str(text.trim_start_matches('\u{feff}'));
    let path = serde_core::Deserializer::deserialize_map(&mut input, Location(key))?;
    input.end()?;
    Ok(path)
}

struct Location<'a>(&'a str);

impl<'de> serde_core::de::Visitor<'de> for Location<'_> {
    type Value = PathBuf;

    fn expecting(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(out, "a record with one absolute {}", self.0)
    }

    fn visit_map<A: serde_core::de::MapAccess<'de>>(self, mut map: A) -> Result<PathBuf, A::Error> {
        use serde_core::de::{Error, IgnoredAny};
        let mut path = None;
        while let Some(key) = map.next_key::<String>()? {
            if key != self.0 {
                map.next_value::<IgnoredAny>()?;
            } else if path.is_some() {
                return Err(Error::custom("duplicate install location"));
            } else {
                path = Some(map.next_value::<PathBuf>()?);
            }
        }
        path.filter(|p| p.is_absolute() && !p.as_os_str().as_encoded_bytes().contains(&0))
            .ok_or_else(|| Error::custom("missing absolute install location"))
    }
}

/// A validated installation and the launcher file that described it.
#[derive(Clone, Debug)]
pub struct Match {
    /// Epic or KRLauncher file.
    pub source: PathBuf,
    /// Folder containing both expected executables.
    pub install: GameFiles,
}

/// Results retain separate records even if two launchers point to the same folder.
#[derive(Default, Debug)]
pub struct Records {
    /// Matching installations in source order.
    pub games: Vec<Match>,
    /// Read errors, refused guards and unmatched records in an explicit one-level Epic search.
    pub problems: Vec<Problem>,
}

impl Records {
    /// Inspect Epic and KRLauncher in the current Windows environment.
    pub fn system(game: &Game) -> Self {
        Self::system_guarded(game, Search::Exact, |_| Ok(()))
    }

    /// Inspect system records under caller leases. The search setting applies to Epic.
    pub fn system_guarded<G>(game: &Game, epic_search: Search, mut acquire: impl FnMut(&Path) -> io::Result<G>) -> Self {
        let mut results = Self::default();
        if let Some(data) = std::env::var_os("ProgramData") {
            let folder = Path::new(&data).join("Epic/EpicGamesLauncher/Data/Manifests");
            results.epic_in_guarded(game, &folder, epic_search, &mut acquire);
        }
        match crate::roaming() {
            Ok(data) => results.kuro_in_guarded(game, &data.join("KRLauncher"), acquire),
            Err(error) => results.problem(Path::new("FOLDERID_RoamingAppData"), error),
        }
        results
    }

    /// Add Epic records from a Manifests directory.
    pub fn epic_in(&mut self, game: &Game, manifests: &Path) {
        self.epic_in_with(game, manifests, Search::Exact)
    }

    /// Search Epic records using the requested depth without acquiring a lease.
    pub fn epic_in_with(&mut self, game: &Game, manifests: &Path, search: Search) {
        self.epic_in_guarded(game, manifests, search, |_| Ok(()))
    }

    /// Search Epic installation folders under caller leases. One-level searches report unmatched records.
    pub fn epic_in_guarded<G>(
        &mut self, game: &Game, manifests: &Path, search: Search, mut acquire: impl FnMut(&Path) -> io::Result<G>,
    ) {
        for file in self.entries(manifests, false) {
            if file.extension().is_some_and(|s| s.eq_ignore_ascii_case("item")) {
                let found = epic(&file).and_then(|path| search.recorded(game, &path, search == Search::OneLevel, &mut acquire));
                self.check(file, found);
            }
        }
    }

    /// Add game and channel records from a KRLauncher directory.
    pub fn kuro_in(&mut self, game: &Game, launcher: &Path) {
        self.kuro_in_guarded(game, launcher, |_| Ok(()))
    }

    /// Hold caller leases on the recorded KRLauncher root and each immediate child inspected.
    pub fn kuro_in_guarded<G>(
        &mut self, game: &Game, launcher: &Path, mut acquire: impl FnMut(&Path) -> io::Result<G>,
    ) {
        for title in self.entries(launcher, true) {
            for channel in self.entries(&title, true) {
                let file = channel.join("kr_starter_game.json");
                let found = match kuro(&file) {
                    Err(e) if missing_layout(&e) => continue,
                    result => result.and_then(|path| Search::OneLevel.recorded(game, &path, false, &mut acquire)),
                };
                self.check(file, found);
            }
        }
    }

    fn entries(&mut self, root: &Path, folders: bool) -> Vec<PathBuf> {
        let mut paths = Vec::new();
        let entries = match root.read_dir() {
            Ok(dir) => dir,
            Err(error) => {
                self.problem(root, error);
                return paths;
            }
        };
        for entry in entries {
            match entry.and_then(|e| Ok((e.path(), e.file_type()?))) {
                Ok((path, kind)) if (folders && kind.is_dir()) || (!folders && kind.is_file()) => paths.push(path),
                Ok(_) => {}
                Err(error) => self.problem(root, error),
            }
        }
        paths.sort();
        paths
    }

    fn check(&mut self, source: PathBuf, result: io::Result<Option<Located>>) {
        match result {
            Ok(Some(found)) => self.games.push(Match { source, install: found.install }),
            Ok(None) => {}
            Err(error) => self.problems.push(Problem { path: source, error }),
        }
    }

    fn problem(&mut self, path: &Path, error: io::Error) {
        if !missing_layout(&error) {
            self.problems.push(Problem { path: path.into(), error });
        }
    }
}
