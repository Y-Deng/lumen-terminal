#!/usr/bin/env python3
"""Stage pinned Linux x86_64 runtime assets."""
import json
import os
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tools"))
from prepare_runtime import ROOT, prepare

if __name__ == "__main__":
    if sys.platform != "linux" or os.uname().machine != "x86_64":
        raise SystemExit("Linux x86_64 only")
    prepare("linux-x64", json.loads((ROOT / "platforms/linux/runtime.lock.json").read_text()))
