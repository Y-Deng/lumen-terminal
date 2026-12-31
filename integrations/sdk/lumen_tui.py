"""TUI presentation v1. Keep raw terminal input separate from untrusted text."""
from __future__ import annotations

import base64
from collections import OrderedDict
from dataclasses import dataclass
import json
import math
import os
from pathlib import Path
import queue
import re
import secrets
import subprocess
import threading
import time

from lumen_editor import _session, _read

OSC = "\033]777;lumen;"
RESET = "\033[0m"


def presentation(active):
    return OSC + json.dumps(dict(control="presentation", event="start" if active else "stop",
                                 capture_keys=active, pixel_ratio=1)) + "\a"


def images(cols, rows, items):
    frame = dict(v=3, owner="plugin", cols=cols, rows=rows,
                 foreground="#d6dedc", background="#14181b", images=[], items=[])
    for name, y, x, width, height, clip, full in items:
        frame["items"].append(dict(id=str(y), row=y, col=x, width=width, height=height,
                                   content_rows=full, clip_top=clip, kind="image", image=len(frame["images"])))
        frame["images"].append(name)
    return OSC + base64.b64encode(json.dumps(frame).encode()).decode() + "\a"


@dataclass
class Layout:
    name: str
    rows: int
    size: int
    ticket: str = ""

    def line(self, index, width):
        rgb = ";".join(map(str, bytes.fromhex(self.ticket)))
        start = 0x100000 + index * 512
        return f"\033[38;2;{rgb}m" + "".join(map(chr, range(start, start + width))) + RESET


class Renderer:
    """Bounded, lazy composition. Draw the original text until a complete asset arrives."""

    def __init__(self, project):
        self.media, _ = _session("display", "workspace.read")
        self.project = Path(project).resolve(strict=True)
        home = Path(os.environ["LUMEN_HOME"])
        self.binary = home / "bin" / ("lumen-preview.exe" if os.name == "nt" else "lumen-preview")
        metrics = json.loads((home / "integrations/display-metrics.json").read_bytes())
        self.cw, self.ch = metrics["cell_width"], metrics["cell_height"]
        self.cache = OrderedDict()
        self.size = 0
        self.font = None
        self.check_at = 0
        self.pending = set()
        self.requests = queue.Queue(32)
        self.results = queue.Queue()
        self.stop = threading.Event()
        self.thread = threading.Thread(target=self.worker, daemon=True)
        self.thread.start()

    def get(self, kind, source, width):
        key = kind, source, width, self.font
        if key in self.cache:
            self.cache.move_to_end(key)
            return self.cache[key]
        if key not in self.pending and len(self.pending) < 32 and len(source.encode()) <= 32768:
            self.pending.add(key)
            self.requests.put_nowait(key)
        return None

    def poll(self):
        changed = False
        if time.monotonic() >= self.check_at:
            self.check_at = time.monotonic() + 1
            font = (_read(self.media / "display-font.json") or {}).get("font")
            if isinstance(font, (str, type(None))) and font != self.font:
                self.font = font
                changed = True
        while not self.results.empty():
            key, layout = self.results.get_nowait()
            self.pending.remove(key)
            self.cache[key] = layout
            if layout:
                self.size += layout.size
                changed = True
            while len(self.cache) > 128 or self.size > 64 << 20:
                self.discard(self.cache.popitem(last=False)[1])
        return changed

    def discard(self, layout):
        if layout:
            self.size -= layout.size
            try:
                (self.media / layout.name).unlink(missing_ok=True)
            except OSError:
                pass  # The host releases remaining assets with the pane.

    def local_image(self, source):
        # Reject network/device paths before filesystem access, even on Windows.
        if re.search(r'[\x00-\x1f:]|^[/\\]|(?:^|[/\\])\.\.(?:[/\\]|$)', source):
            raise ValueError("Use a local project image")
        file = (self.project / source).resolve(strict=True)
        if not file.is_relative_to(self.project) or file.suffix.lower() not in {
                ".png", ".jpg", ".jpeg", ".gif", ".webp", ".pdf"}:
            raise ValueError("Unsupported image")
        if not file.is_file() or file.stat().st_size > 32 << 20:
            raise ValueError("Invalid image size")
        return [str(file), 1]

    def compose(self, key, children):
        kind, source, width, font = key
        image = kind == "image"
        mode = "--image" if image else "--compose"
        ticket = secrets.token_hex(3)
        body = self.local_image(source) if image else dict(
            ticket=ticket, source=source, kind=kind, width=width * self.cw - 2,
            cell_height=self.ch, foreground="#d6dedc", font=font)
        data = json.dumps(body, ensure_ascii=False).encode()
        if len(data) > 95000:
            return None
        if mode not in children:
            children[mode] = subprocess.Popen([self.binary, mode], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                              stderr=subprocess.DEVNULL, creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))
        p = children[mode]
        p.stdin.write(data + b"\n")
        p.stdin.flush()
        result = json.loads(p.stdout.readline(512 * 1024))
        name = result.get("id", "")
        if not re.fullmatch(r"asset-[a-zA-Z0-9-]+\.lmp", name):
            return None
        size = result["bytes"]
        if image:
            info = result["info"]
            ratio = info["source_height"] / max(1, info["source_width"])
            rows = math.ceil(min(width * self.cw, info["source_width"]) * ratio / self.ch)
            return Layout(name, max(1, min(20, rows)), size)
        if not result.get("vector") or name != f"asset-0000000000000000V7{ticket}.lmp":
            return None
        rows = math.ceil(result["height"] / self.ch)
        if not (0 < rows <= 120 and result["width"] <= width * self.cw + 1):
            (self.media / name).unlink(missing_ok=True)
            return None
        return Layout(name, rows, size, ticket)

    def worker(self):
        children = {}
        while True:
            try:
                key = self.requests.get(timeout=0.15 if not children else 4)
            except queue.Empty:
                key = None
            if self.stop.is_set() or key is None:
                for p in children.values():
                    try:
                        p.stdin.close()
                        p.wait(timeout=1)
                    except (subprocess.TimeoutExpired, OSError):
                        p.kill()
                        p.wait()
                    p.stdout.close()
                children.clear()
                if self.stop.is_set():
                    break
                continue
            try:
                layout = self.compose(key, children)
            except (ValueError, OSError, KeyError, TypeError, RuntimeError):
                layout = None
            self.results.put((key, layout))

    def __enter__(self):
        return self

    def __exit__(self, *exc):
        self.stop.set()
        try:
            self.requests.put_nowait(None)
        except queue.Full:
            pass
        self.thread.join(timeout=2)
        self.poll()
        for layout in self.cache.values():
            self.discard(layout)
