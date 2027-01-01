"""Lumen GUI v1 authoring SDK. Only JSON is shipped to the declarative runtime."""
from __future__ import annotations

import argparse
import base64
import json
import os
from pathlib import Path
import struct
import subprocess
import tempfile
import zlib

VERSION = "0.1.0-alpha.20"


class Page:
    def __init__(self, name):
        self.name, self.body = name, []

    def _add(self, kind, **fields):
        self.body.append(dict(type=kind, **fields))
        return self

    def text(self, value):
        return self._add("text", value=value)

    def math(self, tex):
        return self._add("math", tex=tex)

    def table(self, columns, rows):
        return self._add("table", columns=list(map(str, columns)),
                         rows=[list(map(str, row)) for row in rows])

    def image(self, data: bytes):
        if len(data) > 393216 or not data.startswith(b"\x89PNG\r\n\x1a\n") or len(data) < 33:
            raise ValueError("Expected a PNG up to 384 KiB")
        if not all(0 < n <= 1024 for n in struct.unpack(">II", data[16:24])):
            raise ValueError("PNG dimensions must be 1-1024")
        return self._add("image", png=base64.b64encode(data).decode("ascii"))

    def input(self, placeholder):
        return self._add("input", placeholder=placeholder)

    def list(self, items):
        return self._add("list", items=list(map(str, items)))

    def button(self, label, action):
        return self._add("button", label=label, action=action)


def view(title, *pages):
    return dict(v=1, title=title, pages=[dict(name=p.name, body=p.body) for p in pages])


def _json(obj):
    return json.dumps(obj, ensure_ascii=False, allow_nan=False, indent=2) + "\n"


def _validator():
    here = Path(__file__).resolve().parent
    name = "lumen-plugin.exe" if os.name == "nt" else "lumen-plugin"
    return here.parent / "bin" / name


def check(folder):
    root = Path(folder).resolve(strict=True)
    # The stand-alone distribution carries the same parser as the installer.
    # Never import code from the package being inspected.
    if not _validator().is_file():
        raise RuntimeError("Use the SDK distribution or the installed sdk directory")
    subprocess.run([_validator(), "inspect", root], check=True)


def build(folder, output):
    """Create a new data-only folder. Never copy undeclared files from the project."""
    root, out = Path(folder).resolve(strict=True), Path(output).absolute()
    if out.exists() or out.is_symlink():
        raise FileExistsError(out)
    check(root)
    payload = (root / "plugin.json").read_bytes()
    if json.loads(payload)["entry"] != "view.gui.json":
        raise ValueError("Expected entry view.gui.json")
    with tempfile.TemporaryDirectory(dir=out.parent) as scratch:
        package = Path(scratch) / "package"
        package.mkdir()
        (package / "plugin.json").write_bytes(payload)
        (package / "view.gui.json").write_bytes((root / "view.gui.json").read_bytes())
        check(package)
        package.rename(out)
    print(out)


def _chart():
    """An offline illustrative data plot using only the standard library."""
    def chunk(tag, data):
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data))
    width, height = 560, 108
    raw = bytearray()
    for y in range(height):
        raw.append(0)
        for x in range(width):
            value = 16 + 74 * (x / width) ** 0.64
            color = (26, 36, 45)
            if (y % 24 == 0 or x % 70 == 0):
                color = (44, 57, 67)
            if height - y < value:
                color = (32, 62, 67)
            if abs(height - y - value) < 1.5:
                color = (120, 221, 192)
            raw.extend(color)
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(bytes(raw))) + chunk(b"IEND", b""))


def init(folder, name):
    root = Path(folder)
    root.mkdir(parents=True, exist_ok=False)
    manifest = dict(id=name, command=name, name="粒子速查", api=1, version="1.0.0",
                    min_host=VERSION, entry="view.gui.json", permissions=["display"])
    data = (Page("参考数据").text("静止质量  ·  MeV / c²")
            .input("输入粒子名进行筛选，例如 Muon")
            .table(["粒子", "符号", "质量 (约)"], [
                ["Electron", "e⁻", "0.511"], ["Muon", "μ⁻", "105.658"],
                ["Proton", "p", "938.272"], ["Neutron", "n", "939.565"]])
            .button("清除筛选", "reset")
            .math(r"E^2 = p^2 c^2 + m^2 c^4")
            .text("趋势示意图  ·  模拟数据").image(_chart()))
    notes = (Page("说明").text("操作指南")
             .list(["直接键入名称可筛选表格", "Tab 切换页面", "Esc 返回原来的终端"])
             .button("返回参考数据", "previous"))
    (root / "plugin.json").write_text(_json(manifest), encoding="utf-8")
    (root / "view.gui.json").write_text(_json(view("粒子速查", data, notes)), encoding="utf-8")


def main():
    parser = argparse.ArgumentParser(description="Lumen GUI SDK " + VERSION)
    cmd = parser.add_subparsers(dest="command", required=True)
    for verb in ["init", "check", "build"]:
        part = cmd.add_parser(verb)
        part.add_argument("folder", type=Path)
        if verb == "init":
            part.add_argument("--id", default="labboard")
        if verb == "build":
            part.add_argument("output", type=Path)
    args = parser.parse_args()
    if args.command == "init":
        init(args.folder, args.id)
        check(args.folder)
    elif args.command == "check":
        check(args.folder)
    else:
        build(args.folder, args.output)


if __name__ == "__main__":
    main()
