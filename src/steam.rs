// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeSet;
use std::io;
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};

use crate::{Game, Install, Prefix, Problem, Search, Target, game::component, malformed, vdf};

/// Steam client roots and optional restrictions on title IDs.
#[derive(Clone, Debug, Default)]
pub struct Steam {
    roots: Vec<PathBuf>,
    apps: BTreeSet<NonZeroU32>,
    search: Search,
}

/// A manifest whose installation matched the supplied executable layout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    app: NonZeroU32,
    install: Install,
    library: PathBuf,
    nested: bool,
}

impl Candidate {
    /// App ID confirmed against the manifest name and contents.
    pub fn app_id(&self) -> NonZeroU32 {
        self.app
    }

    /// The validated files. Multiple candidates may share an installation.
    pub fn install(&self) -> &Install {
        &self.install
    }

    /// A one-level match supports discovery only. Steam cannot select a child by app ID.
    pub fn is_nested(&self) -> bool {
        self.nested
    }

    /// Canonical library folder containing the steamapps directory for this record.
    pub fn library(&self) -> &Path {
        &self.library
    }

    /// Default prefix location, even when Steam has not created it yet.
    pub fn prefix_path(&self) -> PathBuf {
        self.library.join("steamapps/compatdata").join(self.app.to_string()).join("pfx")
    }

    pub(crate) fn verify(&self, target: &Target) -> io::Result<()> {
        if self.install != *target.install() {
            return Err(crate::invalid("Steam candidate belongs to a different target"));
        }
        let apps = self.library.join("steamapps");
        let file = apps.join(format!("appmanifest_{}.acf", self.app));
        let folder = install_dir(&file, self.app)?;
        if apps.join("common").join(folder).canonicalize()? != self.install.root() {
            return Err(crate::invalid("Steam installation changed, repeat discovery"));
        }
        if let Some(prefix) = target.prefix()
            && self.prefix_path().canonicalize()? != prefix.root() {
            return Err(crate::invalid("Steam prefix does not match the selected target"));
        }
        Ok(())
    }

    /// Build a Steam request using the default prefix on Linux. Preparation refuses nested matches.
    pub fn launch(&self, program: impl Into<PathBuf>) -> io::Result<crate::Launch> {
        let target = if cfg!(windows) { Target::windows(self.install.clone()) } else { self.proton()? };
        let route = crate::Route::Steam { program: program.into(), candidate: self.clone() };
        Ok(crate::Launch::new(target, route))
    }

    /// Select this candidate with its existing default prefix.
    pub fn proton(&self) -> io::Result<Target> {
        Ok(Target::proton(self.install.clone(), Prefix::open(self.prefix_path())?))
    }
}

/// Matching installations and nonfatal discovery problems.
#[derive(Debug, Default)]
pub struct Survey {
    games: Vec<Candidate>,
    problems: Vec<Problem>,
}

impl Survey {
    /// Candidates in stable library and manifest order.
    pub fn games(&self) -> &[Candidate] {
        &self.games
    }

    /// Errors encountered while reading the selected libraries.
    pub fn problems(&self) -> &[Problem] {
        &self.problems
    }

    fn record<T>(&mut self, path: &Path, result: io::Result<T>) -> Option<T> {
        result.map_err(|error| self.problems.push(Problem { path: path.into(), error })).ok()
    }
}

impl Steam {
    /// Start with explicit Steam client or library roots, each containing steamapps.
    pub fn roots(paths: impl IntoIterator<Item = impl Into<PathBuf>>) -> Self {
        Self { roots: paths.into_iter().map(Into::into).collect(), ..Self::default() }
    }

    /// Search common existing client locations. Call discover to inspect their libraries.
    pub fn system() -> Self {
        Self::roots(system_roots().into_iter().filter(|p| p.join("steamapps").is_dir()))
    }

    /// Restrict discovery to this ID and any others explicitly added.
    pub fn with_app(mut self, id: NonZeroU32) -> Self {
        self.apps.insert(id);
        self
    }

    /// Choose how to search each recorded folder. One-level searches also report unmatched records.
    pub fn with_search(mut self, search: Search) -> Self {
        self.search = search;
        self
    }

    /// Read libraryfolders.vdf and matching app manifests. Never start Steam or create a prefix.
    pub fn discover(&self, game: &Game) -> Survey {
        self.discover_guarded(game, |_| Ok(()))
    }

    /// Acquire a lease per manifest root before validating its files. Refusals appear in
    /// [Survey::problems]. The caller must renew the lease for later reads.
    pub fn discover_guarded<G>(
        &self, game: &Game, mut acquire: impl FnMut(&Path) -> io::Result<G>,
    ) -> Survey {
        let mut survey = Survey::default();
        let mut libraries = BTreeSet::new();
        let mut scanned = BTreeSet::new();
        for path in &self.roots {
            let Some(root) = survey.record(path, path.canonicalize()) else { continue };
            if !scanned.insert(root.clone()) {
                continue;
            }
            libraries.insert(root.clone());
            let vdf = root.join("steamapps/libraryfolders.vdf");
            let entries = match vdf::read(&vdf).and_then(|s| vdf::parse(&s, "libraryfolders")) {
                Ok(data) => data,
                Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
                Err(error) => {
                    survey.problems.push(Problem { path: vdf, error });
                    continue;
                }
            };
            for (index, value) in entries {
                if index.parse::<u32>().is_err() {
                    continue;
                }
                let folder = match value {
                    vdf::Value::Text(path) => path,
                    vdf::Value::Object(fields) => {
                        let Some(p) = survey.record(&vdf, vdf::get(&fields, "path")) else { continue };
                        p.to_owned()
                    }
                };
                let p = Path::new(&folder);
                if !p.is_absolute() {
                    survey.problems.push(Problem { path: vdf.clone(), error: malformed("relative library path") });
                } else if let Some(root) = survey.record(p, p.canonicalize()) {
                    libraries.insert(root);
                }
            }
        }
        for library in libraries {
            let apps = library.join("steamapps");
            let mut ids = self.apps.clone();
            if ids.is_empty() {
                let Some(entries) = survey.record(&apps, apps.read_dir()) else { continue };
                for entry in entries {
                    let Some(entry) = survey.record(&apps, entry) else { continue };
                    let file = entry.file_name();
                    if let Some(id) = file.to_str().and_then(|s| s.strip_prefix("appmanifest_"))
                        .and_then(|s| s.strip_suffix(".acf")).and_then(|s| s.parse::<NonZeroU32>().ok()) {
                        ids.insert(id);
                    }
                }
            }
            for app in ids {
                let path = apps.join(format!("appmanifest_{app}.acf"));
                let folder = match install_dir(&path, app) {
                    Ok(dir) => dir,
                    Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
                    Err(error) => {
                        survey.problems.push(Problem { path, error });
                        continue;
                    }
                };
                let root = apps.join("common").join(folder);
                let report = !self.apps.is_empty() || self.search == Search::OneLevel;
                match self.search.recorded(game, &root, report, &mut acquire) {
                    Ok(Some(crate::discovery::Located { install, nested })) => {
                        survey.games.push(Candidate { app, install, nested, library: library.clone() });
                    }
                    Ok(None) => {}
                    Err(error) => survey.problems.push(Problem { path, error }),
                }
            }
        }
        survey
    }
}

fn install_dir(path: &Path, id: NonZeroU32) -> io::Result<String> {
    let data = vdf::parse(&vdf::read(path)?, "AppState")?;
    let folder = vdf::get(&data, "installdir")?;
    if vdf::get(&data, "appid")? != id.to_string() || !component(folder) {
        return Err(malformed("invalid Steam app ID or install directory"));
    }
    Ok(folder.into())
}

#[cfg(windows)]
fn system_roots() -> Vec<PathBuf> {
    let mut roots = vec![];
    if let Ok(Some(path)) = crate::windows::registry(r"Software\Valve\Steam", "SteamPath") {
        roots.push(path);
    }
    for key in ["ProgramFiles(x86)", "ProgramFiles"] {
        if let Some(path) = std::env::var_os(key) {
            roots.push(PathBuf::from(path).join("Steam"));
        }
    }
    roots
}

#[cfg(not(windows))]
fn system_roots() -> Vec<PathBuf> {
    let mut roots = vec![];
    if let Some(home) = std::env::var_os("HOME") {
        for path in [".steam/steam", ".local/share/Steam", ".var/app/com.valvesoftware.Steam/data/Steam",
                     "snap/steam/common/.steam/steam"] {
            roots.push(Path::new(&home).join(path));
        }
    }
    if let Some(data) = std::env::var_os("XDG_DATA_HOME") {
        roots.push(Path::new(&data).join("Steam"));
    }
    roots
}
