#!/usr/bin/env python3
"""Verify a built .app, including its real Launch Services / GPU / PTY path."""
import base64
import json
import os
from pathlib import Path
import subprocess
import sys
import time

ROOT = Path(__file__).resolve().parents[2]


def prepare_rune(runtime, gui):
    for test in ("capabilities", "worker", "typeset", "scroll"):
        subprocess.run([runtime / "nvim/bin/nvim", "-u", "NONE", "-i", "NONE", "-n",
                        "--headless", "-l", ROOT / f"tests/neovim/nvim_rune_{test}.lua"],
                       cwd=ROOT, env=dict(os.environ, LUMEN_HOME=str(runtime)),
                       timeout=35, check=True)
    subprocess.run(["node", ROOT / "apps/lumen-rune/test-focus.mjs", runtime, gui.parent / "focus"],
                   cwd=ROOT, check=True, timeout=150)
    gui.mkdir()
    for name in ("temp", "zsh", "host-bin"):
        (gui / name).mkdir()
    (gui / "host-bin/nvim").symlink_to("/usr/bin/false")
    (gui / "zsh/.zshrc").write_text("""export PATH="$PWD/host-bin:$PATH"
PS1='ZSH> '
""")
    (gui / "中文日月.txt").write_text("中文日月\n")
    (gui / "inline.md").write_bytes((ROOT / "examples/inline.md").read_bytes())
    (gui / "preview.pdf").write_bytes(base64.b64decode(
        (ROOT / "crates/lumen-media/tests/preview.pdf.b64").read_bytes()))
    return ["--test-session", "--cwd", gui, "--probe"]


def main():
    if sys.platform != "darwin" or len(sys.argv) != 3:
        raise SystemExit("Usage on macOS: verify.py Lumen.app NEW_EVIDENCE_DIRECTORY")
    app, evidence = (Path(arg).resolve() for arg in sys.argv[1:])
    runtime = app / "Contents/Resources/lumen"
    if not (app / "Contents/MacOS/lumen-rune").is_file() or not (runtime / "bin/lumen-preview").is_file():
        raise SystemExit("Expected a Lumen Rune app with its preview worker")
    evidence.mkdir(parents=True, exist_ok=False)
    subprocess.run(["codesign", "--verify", "--deep", "--strict", app], check=True)
    # Both Unix launchers have the same argv, isolation and runtime contract.
    with (evidence / "launchers.json").open("w") as report:
        subprocess.run([sys.executable, ROOT / "platforms/linux/check-linux-runtime.py", runtime],
                       stdout=report, check=True)
    lazy_report = evidence / "lazyvim.json"
    subprocess.run([runtime / "bin/nvim", "--headless", "-i", "NONE",
                    "-c", "luafile tests/neovim/lazyvim.lua"], cwd=ROOT, check=True, timeout=30,
                   env=dict(os.environ, LUMEN_NVIM_STATE=str(evidence / "nvim-state"),
                            LUMEN_TEST_REPORT=str(lazy_report)))
    if json.loads(lazy_report.read_text())["passed"] is not True:
        raise SystemExit(f"LazyVim failed, see {lazy_report}")
    gui = evidence / "gui"
    args = prepare_rune(runtime, gui)
    # Cover Finder startup even when verification runs from a UTF-8 terminal.
    subprocess.run(["open", "-n", "-W", "--env", "LC_ALL=", "--env", "LC_CTYPE=", "--env", "LANG=",
                    app, "--args", *args], check=True, timeout=240)
    if (gui / "failure.txt").exists():
        raise SystemExit((gui / "failure.txt").read_text())
    result = json.loads((gui / "result.json").read_text())
    if result["passed"] is not True:
        raise SystemExit(f"{result['stage']}: {result['failure']} (see {gui})")
    # The app has exited; no shell from either pane should remain.
    for pane in result["panes"]:
        pid = pane["shellPid"]
        deadline = time.monotonic() + 2
        while True:
            try:
                os.kill(pid, 0)
            except ProcessLookupError:
                break
            if time.monotonic() >= deadline:
                raise SystemExit(f"Shell {pid} survived window close")
            time.sleep(0.05)
    subprocess.run(["codesign", "--verify", "--deep", "--strict", app], check=True)
    print(f"Passed bundle, launcher, LazyVim, GUI and shell-exit checks. Evidence in {evidence}")


if __name__ == "__main__":
    main()
