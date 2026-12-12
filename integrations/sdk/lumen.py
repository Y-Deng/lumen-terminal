"""Publish to the current Lumen pane without installing any Python packages."""
from __future__ import annotations

import csv
import io
import os
from pathlib import Path
import subprocess


def _call(*args: str, text: str | None = None) -> None:
    home = os.environ.get("LUMEN_HOME")
    if not home:
        raise RuntimeError("Run the script in a Lumen pane")
    program = Path(home, "bin", "lumen.exe" if os.name == "nt" else "lumen")
    subprocess.run([str(program), *args], input=None if text is None else text.encode("utf-8"), check=True)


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
    def math(self, tex: str) -> None:
        _call("math", text=tex)

    def markdown(self, source: str) -> None:
        _call("markdown", text=source)

    def image(self, path: os.PathLike | str, *, page: int | None = None) -> None:
        args = [] if page is None else ["--page", str(page)]
        _call("show", os.fspath(path), *args)

    def table(self, rows) -> None:
        _call("table", text=_csv(rows))

    def plot(self, x, y=None) -> None:
        """Provide y values, (x, y) rows, or two equal-length sequences."""
        _call("plot", text=_csv(x if y is None else zip(x, y, strict=True)))


display = _Display()
