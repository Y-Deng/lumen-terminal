"""Exercise a released SDK and frozen installation, with no project imports."""
import argparse
from pathlib import Path
import hashlib
import json
import os
import subprocess
import sys


def inspect_revisions(runtime: Path, sdk: Path, d: Path):
    d = d.resolve()
    d.mkdir(parents=True)
    env = dict(os.environ, LUMEN_PLUGIN_STATE=str(d / 'state'), LUMEN_GUI_ONLY='1',
               TEMP=str(d), TMP=str(d))
    src = d / "独立工程"
    tool = sdk.resolve() / "sdk/lumen_gui.py"
    exe = runtime.resolve() / "bin/lumen.exe"
    host = runtime / "Lumen-Rune.exe"
    before = hashlib.sha256(host.read_bytes()).hexdigest()
    report = []

    def run(*args, ok=True):
        p = subprocess.run(args, capture_output=True, env=env, cwd=d, timeout=20)
        msg = (p.stdout + p.stderr).decode("utf-8", "replace")[:1500]
        report.append(dict(cmd=[str(x) for x in args[1:]], code=p.returncode, msg=msg))
        write(d / "checks.json", report)
        if (p.returncode == 0) != ok or (not ok and p.returncode != 1):
            raise RuntimeError(report[-1])
        return msg

    def write(path, value):
        path.write_text(json.dumps(value, ensure_ascii=False, indent=2), encoding="utf-8")

    def dev(*args, **kw):
        return run(sys.executable, "-I", tool, *args, **kw)

    def cli(*args, **kw):
        return run(exe, "plugin", *args, **kw)

    def expect(version):
        if version not in cli("list"):
            raise RuntimeError(report[-1])

    dev("init", src)
    dev("check", src)
    dev("build", src, d / "v1")
    cli("install", d / "v1")
    mp, vp = src / "plugin.json", src / "view.gui.json"
    manifest, doc = json.loads(mp.read_bytes()), json.loads(vp.read_bytes())
    manifest["version"] = "1.1.0"
    doc["title"] = "第二版"
    write(vp, doc)
    write(mp, manifest)
    dev("build", src, d / "v2")
    cli("update", d / "v2")
    expect("1.1.0")
    manifest["version"] = "1.2.0"
    write(mp, dict(manifest, permissions=["display", "editor.write"]))
    dev("check", src, ok=False)
    cli("update", src, ok=False)
    write(mp, manifest)
    button = dict(type="button", action="execute", label="x")
    write(vp, dict(doc, pages=[dict(name="test", body=[button])]))
    dev("check", src, ok=False)
    cli("update", src, ok=False)
    expect("1.1.0")
    write(vp, doc)
    (src / "main.py").write_text("raise AssertionError()", encoding="ascii")
    write(mp, dict(manifest, entry="main.py"))
    cli("update", src, ok=False)
    cli("rollback", "labboard")
    expect("1.0.0")
    cli("disable", "labboard")
    cli("run", "labboard", ok=False)
    cli("enable", "labboard")
    cli("remove", "labboard")
    cli("run", "labboard", ok=False)
    if hashlib.sha256(host.read_bytes()).hexdigest() != before:
        raise RuntimeError("Host was replaced")
    print("GUI lifecycle", len(report), "checks passed,",
          sum(t["code"] != 0 for t in report), "expected refusals")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ("runtime", "sdk", "output"):
        parser.add_argument(arg, type=Path)
    options = parser.parse_args()
    inspect_revisions(options.runtime, options.sdk, options.output)
