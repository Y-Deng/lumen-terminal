#!/usr/bin/env python3
"""Build a host-architecture, ad-hoc signed Lumen.app with its offline runtime."""
import json
import os
from pathlib import Path
import plistlib
import shutil
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[2]


def run(*args):
    subprocess.run(args, cwd=ROOT, check=True)


def cargo_notices(runtime, metadata):
    included = {node["id"] for node in metadata["resolve"]["nodes"]}
    inventory = []
    for package in metadata["packages"]:
        if not package["source"] or package["id"] not in included:
            continue
        folder = Path(package["manifest_path"]).parent
        names = {p.name for p in folder.iterdir()
                 if p.name.lower().startswith(("license", "licence", "copying", "copyright", "notice"))}
        if package["license_file"]:
            names.add(package["license_file"])
        target = runtime / "third-party/cargo" / (package["name"] + "-" + package["version"])
        for name in sorted(names):
            src = (folder / name).resolve()
            if not src.is_relative_to(folder):
                raise ValueError(f"License outside crate: {src}")
            dest = target / src.relative_to(folder)
            dest.parent.mkdir(parents=True, exist_ok=True)
            if src.is_dir():
                shutil.copytree(src, dest)
            else:
                shutil.copy2(src, dest)
        inventory.append({k: package[k] for k in ("name", "version", "repository", "license")})
    (runtime / "third-party/cargo.json").write_text(json.dumps(inventory, indent=2))


def main():
    if sys.platform != "darwin" or sys.version_info < (3, 12):
        raise SystemExit("Run on macOS with Python 3.12+")
    if len(sys.argv) > 2:
        raise SystemExit("Usage: package.py [NEW_DESTINATION.app]")
    dest = Path(sys.argv[1] if len(sys.argv) == 2 else ROOT / "dist/Lumen.app").absolute()
    if dest.suffix != ".app" or os.path.lexists(dest):
        raise SystemExit("Choose a new .app destination")
    arch = os.uname().machine
    triple = {"arm64": "aarch64", "x86_64": "x86_64"}[arch] + "-apple-darwin"
    run("cargo", "build", "--workspace", "--release", "--locked")
    metadata = json.loads(subprocess.check_output(
        ["cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", triple], cwd=ROOT))
    binaries = Path(metadata["target_directory"]) / "release"
    version = next(p["version"] for p in metadata["packages"] if p["name"] == "lumen-iced")
    dest.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix=".lumen-package-", dir=dest.parent) as tmp:
        app = Path(tmp) / "Lumen.app"
        contents = app / "Contents"
        resources = contents / "Resources"
        runtime = resources / "lumen"
        (contents / "MacOS").mkdir(parents=True)
        resources.mkdir()
        run(sys.executable, ROOT / "platforms/macos/prepare-macos.py", runtime)
        (runtime / "bin").mkdir()
        for name, target in [("lumen-iced", contents / "MacOS/lumen-iced"),
                             ("lumen-media", runtime / "bin/lumen-media"),
                             ("lumen-nvim", runtime / "bin/nvim"), ("lumen-yazi", runtime / "bin/yazi")]:
            shutil.copy2(binaries / name, target)
            run("lipo", "-verify_arch", arch, target)
            run("strip", "-S", target)
            run("codesign", "--force", "--sign", "-", target)
        run("lipo", "-verify_arch", arch, runtime / "nvim/bin/nvim")
        for name in ["yazi", "ya"]:
            run("lipo", "-verify_arch", arch, runtime / "yazi" / name)
        cargo_notices(runtime, metadata)
        run("sips", "-s", "format", "icns", ROOT / "assets/icons/lumen.png", "--out", resources / "Lumen.icns")
        with (contents / "Info.plist").open("wb") as plist:
            plistlib.dump({
                "CFBundleIdentifier": "io.github.y-deng.lumen-terminal",
                "CFBundleName": "Lumen", "CFBundleExecutable": "lumen-iced",
                "CFBundlePackageType": "APPL", "CFBundleIconFile": "Lumen.icns",
                "CFBundleShortVersionString": version.partition("-")[0],
                "CFBundleVersion": version.partition("-")[0],
                "NSHighResolutionCapable": True, "LSApplicationCategoryType": "public.app-category.utilities",
            }, plist)
        run("codesign", "--force", "--sign", "-", app)
        run("codesign", "--verify", "--deep", "--strict", app)
        if os.path.lexists(dest):
            raise SystemExit("Destination appeared during packaging")
        app.rename(dest)
    print(f"{dest} ({version}, {arch})")


if __name__ == "__main__":
    main()
