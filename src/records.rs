// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::io;
use std::path::{Path, PathBuf};

use crate::{Game, Install, Problem, game::component, malformed, windows::registry};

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
    let text = crate::vdf::read(file)?;
    let fields = serde_json::from_str::<serde_json::Value>(text.trim_start_matches('\u{feff}'))?;
    let path = fields.get(key).and_then(|v| v.as_str()).map(PathBuf::from)
        .filter(|p| p.is_absolute() && !p.as_os_str().as_encoded_bytes().contains(&0));
    path.ok_or_else(|| malformed("missing absolute install location"))
}

/// A validated installation and the launcher file that described it.
#[derive(Clone, Debug)]
pub struct Match {
    /// Epic or KRLauncher file.
    pub source: PathBuf,
    /// Folder containing both expected executables.
    pub install: Install,
}

/// Results retain separate records even if two launchers point to the same folder.
#[derive(Default, Debug)]
pub struct Records {
    /// Matching installations in source order.
    pub games: Vec<Match>,
    /// Malformed or unreadable records. Unrelated game layouts are skipped.
    pub problems: Vec<Problem>,
}

impl Records {
    /// Inspect Epic and KRLauncher in the current Windows environment.
    pub fn system(game: &Game) -> Self {
        let mut results = Self::default();
        if let Some(data) = std::env::var_os("ProgramData") {
            let folder = Path::new(&data).join("Epic/EpicGamesLauncher/Data/Manifests");
            results.epic_in(game, &folder);
        }
        match crate::roaming() {
            Ok(data) => results.kuro_in(game, &data.join("KRLauncher")),
            Err(error) => results.problem(Path::new("FOLDERID_RoamingAppData"), error),
        }
        results
    }

    /// Add Epic records from a Manifests directory.
    pub fn epic_in(&mut self, game: &Game, manifests: &Path) {
        for file in self.entries(manifests, false) {
            if file.extension().is_some_and(|s| s.eq_ignore_ascii_case("item")) {
                self.check(file.clone(), epic(&file).and_then(|path| game.at(path)));
            }
        }
    }

    /// Add game and channel records from a KRLauncher directory.
    pub fn kuro_in(&mut self, game: &Game, launcher: &Path) {
        for title in self.entries(launcher, true) {
            for channel in self.entries(&title, true) {
                let file = channel.join("kr_starter_game.json");
                let install = kuro(&file).and_then(|path| game.locate(path));
                self.check(file, install);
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

    fn check(&mut self, source: PathBuf, result: io::Result<Install>) {
        match result {
            Ok(install) => self.games.push(Match { source, install }),
            Err(error) => self.problem(&source, error),
        }
    }

    fn problem(&mut self, path: &Path, error: io::Error) {
        if error.kind() != io::ErrorKind::NotFound {
            self.problems.push(Problem { path: path.into(), error });
        }
    }
}
