#!/usr/bin/env python3
"""Build a host-architecture, ad-hoc signed Lumen.app with its offline runtime."""
import argparse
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


def cargo_notices(runtime, metadata, name_dir="cargo"):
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
        target = runtime / "third-party" / name_dir / (package["name"] + "-" + package["version"])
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
    (runtime / "third-party" / (name_dir + ".json")).write_text(json.dumps(inventory, indent=2))


def build(triple):
    def metadata(*cargo):
        return json.loads(subprocess.check_output(
            ["cargo", *cargo, "metadata", "--format-version", "1", "--locked",
             "--filter-platform", triple], cwd=ROOT))

    run("cargo", "build", "--release", "--locked", "-p", "lumen-media", "-p", "lumen-tools", "-p", "lumen-launchers")
    shared = metadata()
    tools = Path(shared["target_directory"]) / "release"
    run("node", "apps/lumen-rune/prepare.mjs")
    manifest = "apps/lumen-rune/Cargo.toml"
    run("cargo", "+1.99.1", "build", "--release", "--locked", "--manifest-path", manifest)
    app = json.loads(subprocess.check_output(
        ["cargo", "+1.99.1", "metadata", "--format-version", "1", "--locked",
         "--filter-platform", triple, "--manifest-path", manifest], cwd=ROOT))
    return shared, app, tools, Path(app["target_directory"]) / "release"


def rune_notices(runtime, app):
    cargo_notices(runtime, app, "rune-cargo")
    upstream = ROOT / "runtime/lumen-rune-src-521264d"
    names = subprocess.check_output(["git", "ls-files", "-z"], cwd=upstream).decode().split("\0")
    for name in names:
        if Path(name).name.lower().startswith(("license", "notice", "ofl.txt", "copying")):
            dest = runtime / "third-party/rune" / name
            dest.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(upstream / name, dest)
    shutil.copy2(ROOT / "apps/lumen-rune/fonts/LICENSE-NerdFonts.txt", runtime / "third-party/rune")
    shutil.copy2(ROOT / "apps/lumen-rune/sample.md", runtime)


def main():
    if sys.platform != "darwin" or sys.version_info < (3, 12):
        raise SystemExit("Run on macOS with Python 3.12+")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("destination", type=Path, nargs="?")
    args = parser.parse_args()
    binary = "lumen-rune"
    title = "Lumen Rune"
    dest = (args.destination or ROOT / "dist" / (title + ".app")).absolute()
    if dest.suffix != ".app" or os.path.lexists(dest):
        raise SystemExit("Choose a new .app destination")
    arch = os.uname().machine
    triple = {"arm64": "aarch64", "x86_64": "x86_64"}[arch] + "-apple-darwin"
    shared, app_meta, tools, gui = build(triple)
    version = next(p["version"] for p in app_meta["packages"] if p["name"] == binary)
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
        programs = [(gui / binary, contents / "MacOS" / binary)]
        for name, alias in [("lumen-media", "lumen-media"), ("lumen", "lumen"),
                            ("lumen-rich", "lumen-rich"), ("lumen-nvim", "nvim"), ("lumen-plugin", "yazi"),
                            ("lumen-plugin", "lumen-plugin")]:
            programs.append((tools / name, runtime / "bin" / alias))
        yazi = runtime / "extensions/yazi"
        (yazi / "bin").mkdir(parents=True)
        (yazi / "integrations").mkdir()
        (runtime / "yazi").rename(yazi / "yazi")
        (runtime / "integrations/yazi").rename(yazi / "integrations/yazi")
        shutil.copy2(ROOT / "extensions/yazi/plugin.unix.json", yazi / "plugin.json")
        shutil.copytree(ROOT / "integrations/sdk", runtime / "sdk", ignore=shutil.ignore_patterns("__pycache__"))
        programs.append((tools / "lumen-yazi", yazi / "bin/adapter"))
        programs.append((gui / "lumen-preview", runtime / "bin/lumen-preview"))
        for source, target in programs:
            shutil.copy2(source, target)
            run("lipo", "-verify_arch", arch, target)
            run("strip", "-S", target)
            run("codesign", "--force", "--sign", "-", target)
        run("lipo", "-verify_arch", arch, runtime / "nvim/bin/nvim")
        for name in ["yazi", "ya"]:
            run("lipo", "-verify_arch", arch, yazi / "yazi" / name)
        cargo_notices(runtime, shared)
        rune_notices(runtime, app_meta)
        run("sips", "-s", "format", "icns", ROOT / "assets/icons/lumen.png", "--out", resources / "Lumen.icns")
        with (contents / "Info.plist").open("wb") as plist:
            plistlib.dump({
                "CFBundleIdentifier": "io.github.y-deng.lumen-terminal.rune",
                "CFBundleName": title, "CFBundleExecutable": binary,
                "CFBundlePackageType": "APPL", "CFBundleIconFile": "Lumen.icns",
                "CFBundleShortVersionString": version.partition("-")[0],
                "LumenBuildVersion": version,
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
