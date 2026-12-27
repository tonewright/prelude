// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Checks this repository against the rules of CLAUDE.md that a machine can check.

use metronome::{crates, docs, rule, sources, Check, Fault, Rule};

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
const WINDOWS: [&str; 3] = ["windows-sys", "serde_json", "serde_core"];
const UNSAFE: [&str; 3] = ["src/platform/windows/process.rs", "src/platform/windows/registry.rs", "src/platform/windows/shell.rs"];

fn file_lines() -> Rule<'static> {
    rule("file-lines", "split the file by subject", |repo| {
        let long = repo.files(&[".rs"]).map(|(at, text)| (at, text.lines().count())).filter(|(_, lines)| *lines > 500);
        long.map(|(at, lines)| Fault::at(at, format!("{lines} lines, over 500")).weighing(lines)).collect()
    })
}

fn header() -> Rule<'static> {
    rule("header", "begin the file with the two SPDX lines of the others", |repo| {
        let headed = |text: &str| {
            let mut lines = text.lines();
            let owner = lines.next().and_then(|line| line.strip_prefix("// SPDX-FileCopyrightText: ")?.strip_suffix(" stringwright"));
            owner.is_some_and(|year| year.len() == 4 && year.parse::<u16>().is_ok()) && lines.next() == Some("// SPDX-License-Identifier: GPL-3.0-or-later")
        };
        repo.files(&[".rs"]).filter(|(_, text)| !headed(text)).map(|(at, _)| Fault::at(at, "does not begin with its header")).collect()
    })
}

fn os_calls() -> Rule<'static> {
    rule("os-call", "move it to src/platform", |repo| {
        let shared = repo.lines(&[".rs"]).filter(|line| line.path.starts_with("src/") && !line.path.starts_with("src/platform/"));
        shared.filter(|line| line.text.contains("std::os::") || line.text.contains("windows_sys::")).map(|line| line.fault("calls the OS")).collect()
    })
}

fn opens_unsafe(line: &str) -> bool {
    let block = |at: usize| !line[..at].ends_with(|c: char| c.is_alphanumeric() || c == '_') && line[at + "unsafe".len()..].trim_start().starts_with('{');
    line.match_indices("unsafe").any(|(at, _)| block(at))
}

fn unsafe_in_its_files() -> Rule<'static> {
    rule("unsafe-file", "write it in safe code, or move it to a file of the list in rules.rs", |repo| {
        let elsewhere = repo.lines(&[".rs"]).filter(|line| !UNSAFE.contains(&line.path));
        elsewhere.filter(|line| opens_unsafe(line.text) || line.text.contains("allow(unsafe_code)")).map(|line| line.fault("is unsafe")).collect()
    })
}

fn unsafe_explained() -> Rule<'static> {
    rule("unsafe-reason", "say why the block is sound on the line before it, after `// SAFETY: `", |repo| {
        let mut before = "";
        let mut faults = Vec::new();
        for line in repo.lines(&[".rs"]) {
            if opens_unsafe(line.text) && !(line.number > 1 && before.trim_start().starts_with("// SAFETY: ")) {
                faults.push(line.fault("does not say why it is sound"));
            }
            before = line.text;
        }
        faults
    })
}

// Reads the manifest's lines, so what it cannot place is a fault: a second table, a dotted key, a renamed crate.
fn dependencies() -> Rule<'static> {
    rule("dependency", "keep the portable library without dependencies, and those of Windows few, reviewed and from the registry", |repo| {
        let (mut faults, mut named, mut windows) = (Vec::new(), Vec::new(), false);
        for line in repo.lines(&["Cargo.toml"]).filter(|line| line.path == "Cargo.toml" && !line.text.trim_start().starts_with('#')) {
            if line.text.trim_start().starts_with('[') {
                windows = line.text == "[target.'cfg(windows)'.dependencies]";
            }
            if !windows && line.text.contains("dependencies") {
                faults.push(line.fault("is no table of Windows dependencies"));
            } else if windows && let Some((name, value)) = line.text.split_once('=') {
                let value = value.replace(' ', "");
                named.push(name.trim());
                if !WINDOWS.contains(&name.trim()) || ["git=", "path=", "registry=", "package="].iter().any(|from| value.contains(from)) {
                    faults.push(line.fault("is not a reviewed dependency from the registry"));
                }
            }
        }
        faults.extend(WINDOWS.iter().filter(|name| !named.contains(name)).map(|name| Fault::at("Cargo.toml", format!("no longer has {name}: take it out of rules.rs"))));
        faults
    })
}

fn indexed() -> Rule<'static> {
    rule("doc-index", "add a row for the doc to DECISIONS.md", |repo| {
        let index = repo.text("DECISIONS.md");
        let docs = repo.files(&[".md"]).filter(|(at, _)| *at != "DECISIONS.md" && (!at.contains('/') || at.starts_with("docs/")));
        docs.filter(|(at, _)| !index.contains(&format!("({at})"))).map(|(at, _)| Fault::at(at, "has no row in DECISIONS.md")).collect()
    })
}

fn titles() -> Rule<'static> {
    rule("doc-title", "begin with a level-one title and an empty line", |repo| {
        let titled = |at: &str, text: &str| {
            let Some((title, _)) = text.split_once("\n\n") else { return false };
            if at == "README.md" {
                title == r#"<h1 align="center">Prelude</h1>"#
            } else {
                title.len() > 2 && title.starts_with("# ") && !title.contains('\n')
            }
        };
        repo.files(&[".md"]).filter(|(at, text)| *at != "AGENTS.md" && !titled(at, text))
            .map(|(at, _)| Fault::at(at, "does not begin with its title")).collect()
    })
}

#[test]
fn the_repository_holds_its_rules() {
    Check::new(ROOT, "tools/checks")
        .rule(crates::order(&["."]))
        .rule(dependencies())
        .rule(file_lines())
        .rule(header())
        .rule(sources::catch_all_names())
        .rule(os_calls())
        .rule(unsafe_in_its_files())
        .rule(unsafe_explained())
        .rule(titles())
        .rule(indexed())
        .rule(docs::size(24_000))
        .rule(docs::links())
        .hold();
}
