// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt;
use std::io;
use std::path::{Path, PathBuf};

use crate::{paths::component, invalid};

/// A drive-absolute path interpreted by the Windows application.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuestPath(String);

impl GuestPath {
    /// Parse a path without traversals, devices, network shares or alternate streams.
    pub fn parse(text: &str) -> io::Result<Self> {
        let bytes = text.as_bytes();
        if bytes.len() < 3 || !bytes[0].is_ascii_alphabetic() || bytes[1] != b':' || !matches!(bytes[2], b'/' | b'\\') {
            return Err(invalid("expected a Windows drive and absolute path"));
        }
        let mut path = format!("{}:\\", (bytes[0] as char).to_ascii_uppercase());
        let tail = &text[3..];
        if !tail.is_empty() {
            if !tail.split(['/', '\\']).all(component) {
                return Err(invalid("invalid Windows path component"));
            }
            path.push_str(&tail.replace('/', "\\"));
        }
        Ok(Self(path))
    }

    /// The spelling to give the guest program.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for GuestPath {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(&self.0)
    }
}

/// A snapshot of an existing prefix and drive mappings visible to this process.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Prefix {
    root: PathBuf,
    drives: Vec<(char, PathBuf)>,
}

impl Prefix {
    /// Open a prefix containing drive_c and dosdevices. Never creates or repairs files.
    pub fn open(root: impl AsRef<Path>) -> io::Result<Self> {
        let root = root.as_ref().canonicalize()?;
        let mut drives = Vec::new();
        for entry in root.join("dosdevices").read_dir()? {
            let entry = entry?;
            let name = entry.file_name();
            let bytes = name.as_encoded_bytes();
            if let [drive, b':'] = bytes && drive.is_ascii_alphabetic() {
                let path = match entry.path().canonicalize() {
                    Ok(path) if path.is_dir() => path,
                    Ok(_) => continue,
                    Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
                    Err(e) => return Err(e),
                };
                drives.push((char::from(drive.to_ascii_uppercase()), path));
            }
        }
        drives.sort();
        if drives.windows(2).any(|s| s[0].0 == s[1].0) {
            return Err(invalid("ambiguous prefix drive"));
        }
        if !drives.contains(&('C', root.join("drive_c").canonicalize()?)) {
            return Err(invalid("prefix lacks a C: mapping to drive_c"));
        }
        Ok(Self { root, drives })
    }

    /// Canonical prefix folder used as WINEPREFIX.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Convert an existing host path using its most specific mapped directory.
    pub fn guest(&self, host: impl AsRef<Path>) -> io::Result<GuestPath> {
        let path = host.as_ref().canonicalize()?;
        let (letter, parts) = self.mapping(&path)?;
        let mut out = format!("{letter}:\\");
        for (i, part) in parts.enumerate() {
            if i != 0 {
                out.push('\\');
            }
            out.push_str(part?);
        }
        Ok(GuestPath(out))
    }

    pub(crate) fn check_guest(&self, canonical: &Path) -> io::Result<()> {
        let (_, mut parts) = self.mapping(canonical)?;
        parts.try_for_each(|part| part.map(|_| ()))
    }

    fn mapping<'a>(&self, path: &'a Path) -> io::Result<(char, impl Iterator<Item = io::Result<&'a str>>)> {
        let (letter, root) = self.drives.iter().rev()
            .filter(|(_, dir)| path.starts_with(dir))
            .max_by_key(|(_, dir)| dir.components().count())
            .ok_or_else(|| invalid("path is outside all guest drives"))?;
        let parts = path.strip_prefix(root).unwrap().iter().map(|part| {
            part.to_str().filter(|s| component(s))
                .ok_or_else(|| invalid("host path cannot be represented in Windows"))
        });
        Ok((*letter, parts))
    }

    /// Resolve an existing guest path with exact host case. Refuse escaping symlinks.
    pub fn host(&self, path: &GuestPath) -> io::Result<PathBuf> {
        let drive = path.0.as_bytes()[0] as char;
        let (_, base) = self.drives.iter().find(|(letter, _)| *letter == drive)
            .ok_or_else(|| invalid("unmapped guest drive"))?;
        let mut host = base.clone();
        for part in path.0[3..].split('\\').filter(|s| !s.is_empty()) {
            host.push(part);
        }
        let host = host.canonicalize()?;
        if !host.starts_with(base) {
            return Err(invalid("guest path leads outside its drive"));
        }
        Ok(host)
    }

    /// Existing roaming data folder for an explicitly selected prefix user.
    pub fn roaming(&self, user: &str) -> io::Result<PathBuf> {
        self.app_data(user, "Roaming")
    }

    /// Existing local data folder for the selected guest user, in the same prefix as [Self::roaming].
    pub fn local(&self, user: &str) -> io::Result<PathBuf> {
        self.app_data(user, "Local")
    }

    fn app_data(&self, user: &str, kind: &str) -> io::Result<PathBuf> {
        if !component(user) {
            return Err(invalid("invalid prefix user name"));
        }
        let path = self.host(&GuestPath::parse(&format!(r"C:\users\{user}\AppData\{kind}"))?)?;
        if !path.is_dir() {
            return Err(invalid("application data path is not a directory"));
        }
        Ok(path)
    }
}
