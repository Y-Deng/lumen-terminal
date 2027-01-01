"""Assemble the independent SDK from verified installed files, never a source tree."""
import argparse
import hashlib
import json
from pathlib import Path
import zipfile

p = argparse.ArgumentParser()
p.add_argument("runtime", type=Path)
p.add_argument("output", type=Path)
args = p.parse_args()
manifest = json.loads((args.runtime / "manifest.json").read_bytes())
if manifest["platform"] != "windows-x64" or manifest["sourceDirty"]:
    raise ValueError("expected a clean Windows build")
out = args.output / ("Lumen-Plugin-SDK-" + manifest["version"] + "-windows-x64.zip")
out.parent.mkdir(parents=True, exist_ok=True)
names = ["bin/lumen-plugin.exe", "sdk/lumen_gui.py", "sdk/lumen.py",
         "sdk/lumen_editor.py", "sdk/lumen_tui.py", "sdk/lumen.hpp", "sdk/README.md"]
names += sorted(n for n in manifest["files"] if n.startswith(("third-party/rune-cargo/", "third-party/rune-cargo.json")))
index = {}
for name in names:
    if ".." in name or "\\" in name or ":" in name:
        raise ValueError(name)
    sha = hashlib.sha256((args.runtime / name).read_bytes()).hexdigest()
    if manifest["files"][name] != sha:
        raise ValueError(name)
    index[name] = sha
with zipfile.ZipFile(out, "x", compression=zipfile.ZIP_DEFLATED) as z:
    for name in names:
        z.write(args.runtime / name, name)
    z.writestr("sdk.json", json.dumps(dict(version=manifest["version"], files=index,
               sourceCommit=manifest["sourceCommit"]), indent=2))
with out.with_suffix(".zip.sha256").open("x", encoding="ascii") as f:
    print(hashlib.sha256(out.read_bytes()).hexdigest(), " " + out.name, file=f)
print(out)
