# SPDX-FileCopyrightText: 2026 stringwright
# SPDX-License-Identifier: GPL-3.0-or-later

"""Exercise the integration guide's Linux launch check without a real prefix or runner."""

from pathlib import Path
import shlex
import shutil
import subprocess
from tempfile import TemporaryDirectory

root = Path(__file__).resolve().parents[1]
guide = (root / "docs" / "INTEGRATIONS.md").read_text(encoding="utf-8").replace("\\\n", " ")
command = "cargo run --locked --example play -- --check "
lines = [line for line in guide.splitlines() if line.startswith(command)]
if len(lines) != 1:
    raise SystemExit("Expected one read-only play command in the integration guide")

with TemporaryDirectory(prefix="prelude example ") as folder:
    home = Path(folder)
    game = home / "Games/Example"
    runner = home / ".local/bin/umu-run"
    prefix = home / "Prefixes/Example"
    for path in [game / "Start.exe", game / "Bin/Client.exe", runner, home / "Proton/proton"]:
        path.parent.mkdir(parents=True, exist_ok=True)
        path.touch()
    (prefix / "drive_c").mkdir(parents=True)
    (prefix / "dosdevices").mkdir()
    (prefix / "dosdevices/c:").symlink_to("../drive_c")
    (prefix / "dosdevices/g:").symlink_to(game)

    args = [arg.replace("$HOME", folder) for arg in shlex.split(lines[0])]
    output = subprocess.check_output(args, cwd=root, text=True)
    if str(runner) not in output or str(game / "Start.exe") not in output:
        raise SystemExit("The integration guide command did not select the expected runner and game")

    # Each example sees its own name in the process list, even with no installation.
    for example, argv in [("discover", ["Probe.exe"]),
                          ("play", ["--check", "Probe.exe", "Probe.exe", str(home / "absent"), "windows"])]:
        subprocess.run(["cargo", "build", "--locked", "--example", example, "--target-dir", str(home / "build")],
                       cwd=root, check=True)
        probe = shutil.copy(home / "build/debug/examples" / example, home / "Probe.exe")
        result = subprocess.run([probe, *argv], text=True, capture_output=True)
        if result.returncode == 0 or "cannot confirm the game is idle" not in result.stderr:
            raise SystemExit(f"{example} did not reject a running game before discovery")
    print("Integration guide launch and activity checks passed")
