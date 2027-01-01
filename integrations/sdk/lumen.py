"""Publish to the current Lumen pane without installing any Python packages."""
from __future__ import annotations

import csv
import io
import json
import os
from pathlib import Path
import subprocess
from lumen_editor import editor, workspace, _root, _session

__all__ = ["editor", "workspace", "display"]


def _call(*args: str, text: str | None = None) -> None:
    if os.getenv("LUMEN_PLUGIN_ID"):
        _session("display")
    home = os.environ.get("LUMEN_HOME")
    if not home:
        raise RuntimeError("Run the script in a Lumen pane")
    program = Path(home, "bin", "lumen.exe" if os.name == "nt" else "lumen")
    subprocess.run([str(program), *args], input=None if text is None else text.encode("utf-8"), check=True, timeout=30)


def _csv(rows) -> str:
    if isinstance(rows, str):
        return rows
    if hasattr(rows, "to_csv"):
        return rows.to_csv(index=False)
    out = io.StringIO(newline="")
    writer = csv.writer(out, lineterminator="\n")
    for row in rows:
        if isinstance(row, (str, bytes)) or not hasattr(row, "__iter__"):
            row = [row]
        writer.writerow(row)
    return out.getvalue()


class _Display:
    def gui(self, document: dict) -> None:
        """Open a GUI v1 panel in this pane and wait for the close action."""
        _session("display")
        program = Path(os.environ["LUMEN_HOME"], "bin",
                       "lumen-plugin.exe" if os.name == "nt" else "lumen-plugin")
        payload = json.dumps(document, ensure_ascii=False, allow_nan=False).encode("utf-8")
        if len(payload) > 1024 * 1024:
            raise ValueError("View exceeds 1 MiB")
        subprocess.run([str(program), "view"], input=payload, check=True)

    def math(self, tex: str) -> None:
        _call("math", text=tex)

    def markdown(self, source: str) -> None:
        _call("markdown", text=source)

    def image(self, path: os.PathLike | str, *, page: int | None = None) -> None:
        if os.getenv("LUMEN_PLUGIN_ID"):
            _, grant = _session("display")
            file = Path(path).resolve(strict=True)
            roots = [Path(os.environ[key]).resolve(strict=True)
                     for key in ("LUMEN_PLUGIN_DIR", "LUMEN_PLUGIN_DATA") if os.getenv(key)]
            if not any(file.is_relative_to(root) for root in roots):
                _session("workspace.read")
                project = (workspace.current()["root"] if grant.get("origin")
                           else _root(Path(grant["cwd"])))
                if not file.is_relative_to(Path(project)):
                    raise PermissionError("Media path outside workspace")
            path = file
        args = [] if page is None else ["--page", str(page)]
        _call("show", os.fspath(path), *args)

    def pdf(self, path: os.PathLike | str, *, page: int = 1) -> None:
        self.image(path, page=page)

    def table(self, rows) -> None:
        _call("table", text=_csv(rows))

    def plot(self, x, y=None) -> None:
        """Provide y values, (x, y) rows, or two equal-length sequences."""
        _call("plot", text=_csv(x if y is None else zip(x, y, strict=True)))


display = _Display()
