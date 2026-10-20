#!/usr/bin/env python3
"""Fetch pinned Linux runtimes/plugins into an isolated, replaceable staging tree."""
import concurrent.futures
import hashlib
import io
import json
import os
from pathlib import Path, PurePosixPath
import shutil
import sys
import tarfile
import tempfile
import urllib.request
import zipfile

ROOT = Path(__file__).resolve().parents[2]


def download(url, digest, cache):
    archive = cache / digest
    if not archive.exists():
        with urllib.request.urlopen(url, timeout=120) as response:
            data = response.read()
        if hashlib.sha256(data).hexdigest() != digest:
            raise ValueError(f"SHA-256 mismatch: {url}")
        archive.write_bytes(data)
    data = archive.read_bytes()
    if hashlib.sha256(data).hexdigest() != digest:
        raise ValueError(f"Corrupted download cache: {archive}")
    return data


def unzip(data, destination, prefix=None):
    with zipfile.ZipFile(io.BytesIO(data)) as archive:
        for entry in archive.infolist():
            path = PurePosixPath(entry.filename)
            if path.is_absolute() or ".." in path.parts or "\\" in entry.filename:
                raise ValueError(f"Unsafe ZIP path: {path}")
            if prefix is not None and path.parts[0] != prefix:
                raise ValueError(f"Unexpected ZIP root: {path}")
            parts = path.parts[1:]
            if not parts or entry.is_dir():
                continue
            if any(part in ("test", "tests", ".github") for part in parts):
                continue
            if (entry.external_attr >> 16) & 0o170000 == 0o120000:
                raise ValueError(f"Unexpected ZIP symlink: {path}")
            target = destination.joinpath(*parts)
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(archive.read(entry))
            target.chmod(0o755 if (entry.external_attr >> 16) & 0o111 else 0o644)


def main():
    if sys.platform != "linux" or os.uname().machine != "x86_64":
        raise SystemExit("Linux x86_64 only")
    destination = Path(sys.argv[1] if len(sys.argv) > 1 else ROOT / "runtime/linux-x64").resolve()
    if destination.exists():
        raise SystemExit("Choose a NEW staging directory (downloads are cached separately)")
    cache = ROOT / "runtime/downloads/linux"
    cache.mkdir(parents=True, exist_ok=True)
    pins = json.loads((ROOT / "native/runtime-linux.lock.json").read_text())
    plugins = json.loads((ROOT / "native/integrations/nvim/plugins.lock.json").read_text())
    with tempfile.TemporaryDirectory(prefix="lumen-linux-", dir=cache) as scratch:
        stage = Path(scratch) / "stage"
        stage.mkdir()
        for asset in pins["assets"]:
            data = download(asset["url"], asset["sha256"], cache)
            target = stage / asset["destination"]
            if asset["url"].endswith(".zip"):
                unzip(data, target, asset["prefix"])
            else:
                unpack = Path(scratch) / "unpack"
                with tarfile.open(fileobj=io.BytesIO(data)) as archive:
                    archive.extractall(unpack, filter="data")
                shutil.move(unpack / asset["prefix"], target)
            print(f"Verified {asset['name']} {asset['version']}", flush=True)
        for item in pins["files"]:
            target = stage / item["destination"]
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(download(item["url"], item["sha256"], cache))

        def plugin(pin):
            repo = pin["repository"].removeprefix("https://github.com/")
            data = download(f"https://codeload.github.com/{repo}/zip/{pin['commit']}",
                            pin["archiveSha256"], cache)
            unzip(data, stage / "plugins" / pin["name"])
            print(f"Verified plugin {pin['name']}", flush=True)

        with concurrent.futures.ThreadPoolExecutor(max_workers=4) as pool:
            list(pool.map(plugin, plugins))
        for binary in ["nvim/bin/nvim", "yazi/yazi", "yazi/ya"]:
            (stage / binary).chmod(0o755)
        for folder in ["nvim", "yazi"]:
            shutil.copytree(ROOT / "native/integrations" / folder,
                            stage / "integrations" / folder, dirs_exist_ok=True)
        shutil.copytree(ROOT / "native/examples", stage / "examples")
        (stage / "third-party/lazyvim-plugins.json").write_text(json.dumps(plugins, indent=2) + "\n")
        (stage / "runtime-lock.json").write_text(json.dumps(pins, indent=2) + "\n")
        inventory = {
            str(path.relative_to(stage)): hashlib.sha256(path.read_bytes()).hexdigest()
            for path in sorted(stage.rglob("*")) if path.is_file()
        }
        (stage / "runtime-files.json").write_text(json.dumps(inventory, indent=2) + "\n")
        destination.parent.mkdir(parents=True, exist_ok=True)
        shutil.copytree(stage, destination)
    print(destination)


if __name__ == "__main__":
    main()
