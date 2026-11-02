#!/usr/bin/env python3
"""Real installed-launcher checks, including hostile host config and missing assets."""
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

runtime = Path(sys.argv[1]).resolve()
with tempfile.TemporaryDirectory(prefix="lumen-runtime-") as scratch:
    work = Path(scratch)
    host = work / "host-config/nvim"
    host.mkdir(parents=True)
    host_init = host / "init.lua"
    host_init.write_text('error("HOST CONFIG MUST NOT LOAD")\n')
    original = hashlib.sha256(host_init.read_bytes()).hexdigest()
    env = dict(os.environ, LUMEN_NVIM_STATE=str(work / "editor"),
               LUMEN_YAZI_STATE=str(work / "yazi"),
               XDG_CONFIG_HOME=str(host.parent), NVIM_APPNAME="nvim",
               VIMINIT='throw "HOST CONFIG MUST NOT LOAD"',
               YAZI_CONFIG_HOME=str(host.parent), YAZI_FILE_ONE="/does/not/exist")

    def run(binary, args, expected=0, extra=None):
        p = subprocess.run([str(binary), *args], cwd=work, env=env | (extra or {}),
                           capture_output=True, text=True, timeout=30)
        assert p.returncode == expected, (binary, p.returncode, p.stdout, p.stderr)
        return p.stdout + p.stderr

    assert "NVIM v0.12.6" in run(runtime / "bin/nvim", ["--version"])
    assert "26.9.1" in run(runtime / "bin/yazi", ["--version"])
    document = work / "中文 ' ; $ notes.md"
    document.write_text("unchanged source\n")
    check = """lua assert(vim.api.nvim_buf_get_name(0)==vim.env.LUMEN_TEST_FILE);
assert(vim.api.nvim_buf_get_lines(0,0,-1,false)[1]=='unchanged source');
assert(vim.fn.stdpath('config'):find(vim.env.LUMEN_NVIM_STATE,1,true)==1)"""
    run(runtime / "bin/nvim", ["--headless", "-i", "NONE", "-c", check, "-c", "qa!", str(document)],
        extra={"LUMEN_TEST_FILE": str(document)})
    assert document.read_text() == "unchanged source\n"
    profile = work / "editor/config/lumen-iced/init.lua"
    profile.write_text(profile.read_text() + "\nvim.g.lumen_user_setting = 42\n")
    run(runtime / "bin/nvim", ["--headless", "-i", "NONE",
        "-c", "lua assert(vim.g.lumen_user_setting==42)", "-c", "qa!"])
    config = work / "yazi/config/yazi.toml"
    assert "@CACHE_DIR@" not in config.read_text()
    assert 'for = "unix"' in config.read_text()
    assert (work / "yazi/config/plugins/mime-ext.yazi/local.lua").is_file()
    config.write_text(config.read_text() + "\n# user setting survives\n")
    run(runtime / "bin/yazi", ["--version"])
    assert "# user setting survives" in config.read_text()
    assert hashlib.sha256(host_init.read_bytes()).hexdigest() == original
    incomplete = work / "incomplete 中文/bin"
    incomplete.mkdir(parents=True)
    for name in ["nvim", "yazi"]:
        shutil.copy2(runtime / "bin" / name, incomplete / name)
        message = run(incomplete / name, ["--version"], expected=1)
        assert "fallback" in message.lower()
    run(runtime / "bin/nvim", ["--headless", "-i", "NONE", "-c", "cquit 7"], expected=7)
    print(json.dumps({"passed": True, "checks": [
        "pinned nvim/yazi", "Unicode and shell-metacharacter argv",
        "host config untouched", "isolated config and MIME plugin",
        "user edits preserved", "missing runtime refuses host fallback",
        "Neovim exit code preserved", "source file unchanged",
    ]}, ensure_ascii=False, indent=2))
