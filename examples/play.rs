// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Validate an explicit game and launcher, or start them and observe the handoff.

use std::io::{self, Write};

use prelude_launch::{Activity, Game, Launch, Prefix, Session, Snapshot, Steam, Umu};

const USAGE: &str = "usage: play [--check] STARTER CLIENT ROOT windows
       play [--check] STARTER CLIENT ROOT steam STEAM_PROGRAM LIBRARY APP_ID
       play [--check] STARTER CLIENT ROOT umu UMU_PROGRAM PROTON_DIR PREFIX

STARTER and CLIENT are relative to the selected game folder ROOT.
LIBRARY contains steamapps. PREFIX contains drive_c. Supply absolute program paths.
With --check, validate files and print the command without starting a program.";

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args == ["--help"] {
        println!("{USAGE}");
        return Ok(());
    }
    let check = args.first().is_some_and(|s| s == "--check");
    let [starter, client, root, route, rest @ ..] = &args[usize::from(check)..] else {
        return Err(USAGE.into());
    };
    let game = Game::new(starter, client)?;
    if Snapshot::capture().activity(&game) != Activity::Idle {
        return Err("cannot confirm the game is idle".into());
    }
    let install = game.at(root)?;
    let request = match (route.as_str(), rest) {
        ("windows", []) => Launch::windows(install),
        ("umu", [program, proton, prefix]) => {
            Launch::umu(install, Prefix::open(prefix)?, Umu::new(program, proton))
        }
        ("steam", [program, library, id]) => {
            let survey = Steam::roots([library]).with_app(id.parse()?).discover(&game);
            for p in survey.problems() {
                eprintln!("{}  {}", p.path.display(), p.error);
            }
            let library = std::fs::canonicalize(library)?;
            let mut matching = survey.games().iter().filter(|c| c.library() == library && c.install() == &install);
            let one = matching.next().ok_or("no Steam record for this installation in the selected library")?;
            if matching.next().is_some() {
                return Err("ambiguous Steam records".into());
            }
            one.launch(program)?
        }
        _ => return Err(USAGE.into()),
    };

    if check {
        let cmd = request.prepare()?;
        println!("Program  {}", cmd.get_program().to_string_lossy());
        for arg in cmd.get_args() {
            println!("Argument {}", arg.to_string_lossy());
        }
        return Ok(());
    }
    let mut session = request.start()?;
    println!("Started process {}", session.dispatcher_id());
    observe(&mut session)?;
    if let Some(status) = session.dispatcher_exit()? && !status.success() {
        return Err(format!("started process returned {status}").into());
    }
    Ok(())
}

fn observe(session: &mut Session) -> io::Result<()> {
    loop {
        let snapshot = Snapshot::capture();
        let activity = session.observe(&snapshot);
        println!("Game activity  {activity:?}");
        if let Some(problem) = snapshot.problem() {
            eprintln!("Incomplete process list  {problem}");
        }
        if let Some(status) = session.dispatcher_exit()? {
            println!("Started process returned {status}");
        }
        if activity == Activity::Idle {
            return Ok(());
        }
        print!("Enter to check again, q to leave the game alone and quit > ");
        io::stdout().flush()?;
        let mut line = String::new();
        if io::stdin().read_line(&mut line)? == 0 || line.trim() == "q" {
            return Ok(());
        }
    }
}
