#!/usr/bin/env python3
"""Stage the matching Darwin tools and the shared offline editor profile."""
import json
import os
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tools"))
from prepare_runtime import ROOT, prepare

if __name__ == "__main__":
    arch = os.uname().machine
    if sys.platform != "darwin" or arch not in ("arm64", "x86_64"):
        raise SystemExit("Run on an Apple Silicon or Intel Mac")
    if sys.version_info < (3, 12):
        raise SystemExit("Use Python 3.12+ for safe tar extraction")
    assets = json.loads(Path(__file__).with_name("runtime.lock.json").read_text())[arch]
    # These fonts, Lua sources and notices are identical on both Unix ports.
    files = json.loads((ROOT / "platforms/linux/runtime.lock.json").read_text())["files"]
    prepare(f"macos-{arch}", {"architecture": arch, "assets": assets, "files": files})
