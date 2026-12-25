// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! List matching Steam and Windows launcher records without starting a program.

use prelude_launch::{Game, Steam};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if !(2..=3).contains(&args.len()) {
        return Err("usage: discover STARTER CLIENT [STEAM_APP_ID]".into());
    }
    let game = Game::new(&args[0], &args[1])?;
    let mut steam = Steam::system();
    if let Some(app) = args.get(2) {
        steam = steam.with_app(app.parse()?);
    }
    let survey = steam.discover(&game);
    for found in survey.games() {
        println!("Steam {}  {}", found.app_id(), found.install().root().display());
        #[cfg(target_os = "linux")]
        println!("  default prefix  {}", found.prefix_path().display());
    }
    for p in survey.problems() {
        eprintln!("{}  {}", p.path.display(), p.error);
    }
    #[cfg(windows)]
    {
        let records = prelude_launch::records::Records::system(&game);
        for found in records.games {
            println!("{}  {}", found.source.display(), found.install.root().display());
        }
        for p in records.problems {
            eprintln!("{}  {}", p.path.display(), p.error);
        }
    }
    Ok(())
}
