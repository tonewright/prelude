# SPDX-FileCopyrightText: 2026 stringwright
# SPDX-License-Identifier: GPL-3.0-or-later

"""Check source boundaries and documentation with Python 3.10 or later."""

import json
from pathlib import Path
import re
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
errors = []


def check(path, condition, message):
    if not condition:
        errors.append(f"{path.relative_to(ROOT)}: {message}")


manifest = ROOT / "Cargo.toml"
command = ["cargo", "metadata", "--locked", "--offline", "--format-version", "1", "--no-deps"]
packages = json.loads(subprocess.check_output(command, cwd=ROOT))["packages"]
check(manifest, len(packages) == 1, "keep a single standalone crate")
deps = packages[0]["dependencies"]
check(manifest, all(d["target"] == "cfg(windows)" for d in deps), "keep the portable library dependency-free")
check(manifest, {d["name"] for d in deps} == {"windows-sys", "serde_json", "serde_core"}, "review Windows dependencies")
check(manifest, all((d["source"] or "").startswith("registry+") for d in deps), "use registry dependencies")

for folder in ("src", "tests", "examples", "benches"):
    for path in (ROOT / folder).rglob("*.rs"):
        text = path.read_text(encoding="utf-8")
        check(path, len(text.splitlines()) <= 500, "over 500 lines")
        check(path, re.match(r"// SPDX-FileCopyrightText: \d{4} stringwright\n"
                             r"// SPDX-License-Identifier: GPL-3.0-or-later\n", text), "missing SPDX header")
        check(path, path.stem not in {"common", "util", "helpers", "misc"}, "choose a subject name")
        relative = path.relative_to(ROOT).as_posix()
        if folder == "src" and not relative.startswith("src/platform/"):
            check(path, "std::os::" not in text and "windows_sys::" not in text, "move OS calls to a platform module")
        if relative not in {"src/platform/windows/process.rs", "src/platform/windows/registry.rs",
                            "src/platform/windows/shell.rs"}:
            check(path, not re.search(r"\bunsafe\s*\{|allow\(unsafe_code\)", text), "unexpected unsafe code")
        for block in re.finditer(r"\bunsafe\s*\{", text):
            lines = text.splitlines()
            line = text.count("\n", 0, block.start())
            check(path, line > 0 and lines[line - 1].lstrip().startswith("// SAFETY: "),
                  "explain the unsafe block on the preceding line")

index = (ROOT / "DECISIONS.md").read_text(encoding="utf-8")
for doc in [*ROOT.glob("*.md"), *(ROOT / "docs").rglob("*.md")]:
    text = doc.read_text(encoding="utf-8")
    if doc.name != "AGENTS.md":
        check(doc, re.match(r"# [^\n]+\n\n", text), "start with a title")
    if doc.name != "DECISIONS.md":
        check(doc, f"({doc.relative_to(ROOT).as_posix()})" in index, "missing from DECISIONS.md")
    check(doc, len(text) <= 24000, "over 24000 characters")
    for link in re.findall(r"\]\(([^)]+)\)", text):
        if not link.startswith(("https://", "#")):
            target = (doc.parent / link.split("#")[0]).resolve()
            check(doc, target.is_relative_to(ROOT) and target.is_file(), f"broken local link {link}")

if errors:
    sys.exit("\n".join(errors))
print("Prelude source and documentation checks passed")
