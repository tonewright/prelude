// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Add a launcher without changing Prelude. Run with cargo run --example integration.
//! The stand-in accepts an executable and optional prefix, prints its selection and exits.

use std::path::Path;

use prelude_launch::{Entry, Launch, LaunchTarget, Snapshot};

#[path = "integration/demo.rs"]
mod demo;

fn request(target: LaunchTarget, program: &Path) -> Launch {
    let starter = target.install().executable(Entry::Starter);
    let prefix = target.prefix().map(|p| p.root().to_owned());
    let mut launch = Launch::via(target, program)
        .arg("--open").arg(starter)
        .env("DEMO_PROFILE", "Player One");
    if let Some(prefix) = prefix {
        launch = launch.arg("--prefix").arg(prefix);
    }
    launch
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    if std::env::args_os().len() > 1 {
        return demo::receive();
    }

    let profile = demo::Profile::create()?;
    let target = profile.target()?;
    let launch = request(target, &std::env::current_exe()?);
    let mut session = launch.start()?;
    // Only the demo exits immediately. A real launcher can stay open for the entire game.
    let exit = session.wait_dispatcher()?;
    if !exit.success() {
        return Err("the demo launcher rejected the request".into());
    }
    let activity = session.observe(&Snapshot::capture());
    println!("After the launcher exited  {activity:?}");
    Ok(())
}
