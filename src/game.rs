// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::io;
use std::path::{Path, PathBuf};

use crate::{invalid, paths::executable};

/// An executable in a game's installation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Entry {
    /// The publisher's normal entry point, started in the installation root.
    #[default]
    Starter,
    /// The client itself, started in its own directory.
    Client,
}

/// The two relative executable paths and process names used to recognize a game.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Game {
    starter: PathBuf,
    client: PathBuf,
    client_image: Option<String>,
    busy_images: Vec<String>,
}

impl Game {
    /// Describe a game that starts directly from a single executable.
    pub fn single(executable: &str) -> io::Result<Self> {
        Self::new(executable, executable)
    }

    /// Supply the starter and client relative to the same folder. Either separator works.
    pub fn new(starter: &str, client: &str) -> io::Result<Self> {
        let starter = executable(starter)?;
        let client = executable(client)?;
        let image = |path: &Path| path.file_name().unwrap().to_str().unwrap().to_lowercase();
        let mut client_image = Some(image(&client));
        let mut busy_images = Vec::new();
        if starter != client {
            let name = image(&starter);
            // Equal basenames across two paths cannot identify the client.
            if client_image.as_ref() == Some(&name) {
                client_image = None;
            }
            busy_images.push(name);
        }
        Ok(Self { starter, client, client_image, busy_images })
    }

    pub(crate) fn client_name(&self) -> Option<&str> {
        self.client_image.as_deref()
    }

    pub(crate) fn busy_names(&self) -> &[String] {
        &self.busy_images
    }

    /// Also consider the installation in use while this executable name is running.
    pub fn with_image(mut self, name: &str) -> io::Result<Self> {
        if executable(name)?.components().count() != 1 {
            return Err(invalid("an image must be a file name"));
        }
        let name = name.to_lowercase();
        if self.client_image.as_ref() != Some(&name) && !self.busy_images.contains(&name) {
            self.busy_images.push(name);
        }
        Ok(self)
    }

    /// The path under the installation root.
    pub fn path(&self, entry: Entry) -> &Path {
        match entry {
            Entry::Starter => &self.starter,
            Entry::Client => &self.client,
        }
    }
}
