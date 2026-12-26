// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! List matching Steam and Windows launcher records without starting a program.

use prelude_launch::{Activity, Game, Snapshot, Steam};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    const USAGE: &str = "usage: discover STARTER [CLIENT [STEAM_APP_ID]]";
    if args == ["--help"] {
        println!("{USAGE}");
        return Ok(());
    }
    let game = match args.as_slice() {
        [exe] => Game::single(exe)?,
        [starter, client] | [starter, client, _] => Game::new(starter, client)?,
        _ => return Err(USAGE.into()),
    };
    if Snapshot::capture().activity(&game) != Activity::Idle {
        return Err("cannot confirm the game is idle".into());
    }
    let mut steam = Steam::system();
    if let Some(app) = args.get(2) {
        steam = steam.with_app(app.parse()?);
    }
    let survey = steam.discover(&game);
    println!("Steam matches: {}", survey.games().len());
    for found in survey.games() {
        println!("Steam {}  {}", found.app_id(), found.install().root().display());
        println!("  library  {}", found.library().display());
        #[cfg(target_os = "linux")]
        println!("  default prefix  {}", found.prefix_path().display());
    }
    for p in survey.problems() {
        eprintln!("{}  {}", p.path.display(), p.error);
    }
    #[cfg(windows)]
    {
        let records = prelude_launch::records::Records::system(&game);
        println!("Windows launcher matches: {}", records.games.len());
        for found in records.games {
            println!("{}  {}", found.source.display(), found.install.root().display());
        }
        for p in records.problems {
            eprintln!("{}  {}", p.path.display(), p.error);
        }
    }
    Ok(())
}
