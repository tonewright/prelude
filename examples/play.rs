// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Start an explicitly selected installation through a single route.

use prelude_launch::{Game, Launch, Prefix, Route, Steam, Target, Umu};

const USAGE: &str = "usage: play STARTER CLIENT ROOT windows
       play STARTER CLIENT ROOT steam STEAM_PROGRAM LIBRARY APP_ID
       play STARTER CLIENT ROOT umu UMU_PROGRAM PROTON_DIR PREFIX";

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [starter, client, root, route, rest @ ..] = &args[..] else { return Err(USAGE.into()) };
    let game = Game::new(starter, client)?;
    let install = game.at(root)?;
    let request = match (route.as_str(), rest) {
        ("windows", []) => Launch::new(Target::windows(install), Route::Windows),
        ("umu", [program, proton, prefix]) => {
            let target = Target::proton(install, Prefix::open(prefix)?);
            Launch::new(target, Route::Umu(Umu::new(program, proton)))
        }
        ("steam", [program, library, id]) => {
            let survey = Steam::roots([library]).with_app(id.parse()?).discover(&game);
            for p in survey.problems() {
                eprintln!("{}  {}", p.path.display(), p.error);
            }
            let mut matching = survey.games().iter().filter(|c| c.install() == &install);
            let one = matching.next().ok_or("no Steam record for this installation")?;
            if matching.next().is_some() {
                return Err("ambiguous Steam records".into());
            }
            one.launch(program)?
        }
        _ => return Err(USAGE.into()),
    };
    let mut session = request.start()?;
    println!("Started dispatcher {}", session.dispatcher_id());
    let exit = session.wait_dispatcher()?;
    println!("Dispatcher returned {exit}");
    if !exit.success() {
        return Err("dispatcher failed".into());
    }
    Ok(())
}
