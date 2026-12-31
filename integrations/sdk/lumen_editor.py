"""Local editor protocol v1. Import editor and workspace from lumen."""
from __future__ import annotations

import json
import os
from pathlib import Path
import re
import secrets
import stat
import time
from dataclasses import dataclass

_LIMIT = 256 * 1024
_NONCE = re.compile(r"[a-f0-9]{32}")
_PANE = re.compile(r"lumen-preview-[a-zA-Z0-9]{1,50}")


def _plain(path: Path, kind) -> bool:
    try:
        attrs = path.lstat()
    except OSError:
        return False
    return kind(attrs.st_mode) and not getattr(attrs, "st_file_attributes", 0) & stat.FILE_ATTRIBUTE_REPARSE_POINT


def _read(path: Path) -> dict | None:
    if not _plain(path, stat.S_ISREG):
        return None
    try:
        with path.open("rb") as f:
            data = f.read(_LIMIT + 1)
        if len(data) <= _LIMIT:
            result = json.loads(data)
            if isinstance(result, dict):
                return result
    except (OSError, ValueError, RecursionError):
        pass
    return None


def _write(path: Path, value: dict) -> None:
    data = json.dumps(value, ensure_ascii=False, allow_nan=False).encode()
    if len(data) > _LIMIT:
        raise ValueError("Lumen request exceeds 256 KiB")
    temp = path.with_name(secrets.token_hex(16) + ".tmp")
    fd = os.open(temp, os.O_CREAT | os.O_EXCL | os.O_WRONLY | getattr(os, "O_BINARY", 0), 0o600)
    try:
        with os.fdopen(fd, "wb") as f:
            f.write(data)
        temp.replace(path)
    finally:
        temp.unlink(missing_ok=True)


def _canonical(path: Path) -> str:
    name = path.resolve(strict=True).as_posix()
    return name.lower() if os.name == "nt" else name


def _root(directory: Path) -> str:
    # Mirror integrations/nvim/project.lua including worktree .git files.
    start = directory.resolve(strict=True)
    fallback = None
    for candidate in (start, *start.parents):
        if (candidate / ".lumen-root").exists() or (candidate / ".git").exists():
            return _canonical(candidate)
        if not fallback and any((candidate / f).exists() for f in ("latexmkrc", ".latexmkrc")):
            fallback = candidate
    return _canonical(fallback or start)


def _session(*permissions: str) -> tuple[Path, dict]:
    scope = os.getenv("LUMEN_EDITOR_SCOPE")
    token = os.getenv("LUMEN_PLUGIN_SESSION", "")
    media = Path(os.getenv("LUMEN_MEDIA_DIR", ""))
    if not (scope and _NONCE.fullmatch(token) and media.is_absolute() and _PANE.fullmatch(media.name)
            and _plain(media, stat.S_ISDIR)):
        raise PermissionError("Start this plugin from Lumen")
    grant = _read(media / f"plugin-{token}.json")
    if not (grant and grant.get("v") == 1 and grant.get("scope") == scope
            and grant.get("id") and grant["id"] == os.getenv("LUMEN_PLUGIN_ID")
            and isinstance(grant.get("permissions"), list)):
        raise PermissionError("Missing or obsolete plugin grant")
    missing = set(permissions) - set(grant["permissions"])
    if missing:
        raise PermissionError("Missing plugin permission: " + ", ".join(sorted(missing)))
    return media.resolve(strict=True), grant


@dataclass(frozen=True)
class Target:
    id: str
    root: str
    inbox: Path
    file: str


@dataclass(frozen=True)
class Selection:
    file: str
    text: str
    start_line: int
    start_column: int
    end_line: int
    end_column: int
    modified: bool
    ranges: list[dict]
    target: str


def _selection(data: dict, target: str) -> Selection:
    ranges = data["ranges"]
    start, end = ranges[0]["start"], ranges[-1]["end"]
    return Selection(data["file"], "\n".join(row["text"] for row in ranges), start["line"], start["column"],
                     end["line"], end["column"], data["modified"], ranges, target)


def _targets(media: Path, grant: dict) -> list[Target]:
    origin = grant.get("origin")
    if origin is not None:
        if not isinstance(origin, str) or not _PANE.fullmatch(origin):
            raise PermissionError("Invalid origin pane")
        folders = [media.parent / origin]
        project = None
    else:
        project = _root(Path(grant["cwd"]))
        folders = media.parent.glob("lumen-preview-*")
    targets = []
    for n, folder in enumerate(folders):
        if n >= 4096:
            raise RuntimeError("Too many candidate panes. Launch from Neovim")
        if not _PANE.fullmatch(folder.name) or not _plain(folder, stat.S_ISDIR):
            continue
        d = _read(folder / "nvim-editor.json")
        if not d or d.get("v") != 1 or d.get("scope") != grant["scope"]:
            continue
        key = d.get("id")
        if not (isinstance(key, str) and _NONCE.fullmatch(key) and d.get("inbox") == "nvim-editor-" + key
                and isinstance(d.get("project"), str) and (project is None or d["project"] == project)):
            continue
        inbox = folder / d["inbox"]
        if _plain(inbox, stat.S_ISDIR):
            targets.append(Target(key, d["project"], inbox, d.get("file", "")))
    return targets


def _target(permission: str, target: str | None) -> Target:
    choices = [item for item in _targets(*_session(permission)) if target is None or item.id == target]
    if not choices:
        raise LookupError("No matching Neovim pane. Select a file in the same Lumen project")
    if len(choices) != 1:
        raise LookupError("Multiple editors. Pass target= from editor.instances()")
    return choices[0]


def _request(target: Target, method: str, **params):
    media, grant = _session()
    ticket = secrets.token_hex(16)
    path = target.inbox / f"{ticket}.json"
    ack = target.inbox / f"{ticket}.ack.json"
    _write(path, dict(v=1, id=ticket, createdAt=int(time.time() * 1000), target=target.id,
                      origin=media.name, plugin=grant["id"], project=target.root, cwd=str(Path.cwd()),
                      session=os.environ["LUMEN_PLUGIN_SESSION"], method=method, **params))
    deadline = time.monotonic() + 3
    delay = 0.005
    try:
        while time.monotonic() < deadline:
            result = _read(ack)
            if result and result.get("id") == ticket:
                if result.get("ok") is not True:
                    raise RuntimeError(result.get("error", "Editor rejected request"))
                return result["result"]
            time.sleep(delay)
            delay = min(delay * 1.25, 0.05)
        raise TimeoutError("Editor did not respond; verify the result before retrying")
    finally:
        path.unlink(missing_ok=True)
        ack.unlink(missing_ok=True)


class _Subscription:
    """Latest event wins. The consumer renews a lease while actively waiting."""
    def __init__(self, target: Target, event: str):
        if event not in {"editor.opened", "editor.saved"}:
            raise ValueError("Unsupported editor event")
        self.target = target
        self.event = event
        self.sub = secrets.token_hex(16)
        self.mailbox = target.inbox / f"{self.sub}.event.json"
        self.seq = 0
        self.deadline = 0.0

    def _renew(self):
        _session("workspace.read", "events")
        _request(self.target, "subscribe", event=self.event, sub=self.sub)
        self.deadline = time.monotonic() + 45

    def __enter__(self):
        self._renew()
        return self

    def next(self, timeout: float = 10) -> dict | None:
        if not self.deadline or time.monotonic() > self.deadline + 15:
            raise RuntimeError("Subscription closed or expired. Open another subscription")
        deadline = time.monotonic() + timeout
        while time.monotonic() < deadline:
            if time.monotonic() >= self.deadline:
                self._renew()
            event = _read(self.mailbox)
            if event and event.get("event") == self.event and event["seq"] > self.seq:
                _session("workspace.read", "events")
                self.seq = event["seq"]
                return event
            time.sleep(0.05)
        return None

    def __exit__(self, *args):
        self.deadline = 0
        if self.target.inbox.is_dir():
            _request(self.target, "unsubscribe", event=self.event, sub=self.sub)


class _Editor:
    def instances(self) -> list[Target]:
        return _targets(*_session("workspace.read"))

    def selection(self, *, target: str | None = None, current_line: bool = False) -> Selection:
        pane = _target("editor.selection", target)
        return _selection(_request(pane, "selection", currentLine=current_line), pane.id)

    def open(self, file: str | Path, *, line: int = 1, column: int = 1, target: str | None = None) -> None:
        pane = _target("editor.open", target)
        _request(pane, "open", file=str(Path(pane.root) / file), line=line, column=column)

    def jump(self, file: str | Path, *, line: int = 1, column: int = 1, target: str | None = None) -> str:
        """Ask the active TUI to hand focus to Neovim. Keep this opaque ticket in memory."""
        pane = _target("editor.open", target)
        ticket = _request(pane, "jump", file=str(Path(pane.root) / file), line=line, column=column)
        if not isinstance(ticket, str) or not _NONCE.fullmatch(ticket):
            raise RuntimeError("Invalid editor return ticket")
        return ticket

    def returned(self, ticket: str) -> bool:
        """Consume only the matching return notice, leaving other clients' notices alone."""
        if not _NONCE.fullmatch(ticket):
            raise ValueError("Invalid editor return ticket")
        media, _ = _session("editor.open")
        notice = media / "lcode-return.json"  # protocol v1, shared with the original client
        if (_read(notice) or {}).get("ticket") != ticket:
            return False
        notice.unlink(missing_ok=True)
        return True

    def register(self, text: str, *, target: str | None = None) -> None:
        """Set Neovim's named register l without changing the source buffer."""
        _request(_target("editor.write", target), "register", text=text)

    def scratch(self, text: str, *, target: str | None = None) -> None:
        _request(_target("editor.write", target), "scratch", text=text)

    def subscribe(self, event: str, *, target: str | None = None) -> _Subscription:
        return _Subscription(_target("workspace.read", target), event)

    def draft(self, title: str):
        """Receive explicit LumenSend selections using the existing v1 TUI protocol."""
        return _Draft(title)


class _Workspace:
    def current(self, *, target: str | None = None) -> dict:
        pane = _target("workspace.read", target)
        return dict(_request(pane, "context"), target=pane.id)


class _Draft:
    """One cooperative draft recipient per plugin pane. Never submits a prompt."""
    def __init__(self, title: str):
        if not title or len(title) > 160 or not title.isprintable():
            raise ValueError("Use a short printable title")
        self.title = title
        self.id = secrets.token_hex(16)
        self.media, grant = _session("workspace.read", "editor.selection")
        self.scope = grant["scope"]
        self.plugin = grant["id"]
        self.origin = None
        self.project = _root(Path(grant["cwd"]))
        if grant.get("origin"):
            origin = _targets(self.media, grant)
            if len(origin) != 1:
                raise LookupError("Origin editor closed")
            self.project = origin[0].root
            self.origin = origin[0].id
        self.inbox = self.media / f"lcode-editor-{self.id}"
        self.descriptor = self.media / "lcode-editor.json"
        self.next_update = 0.0

    def _announce(self):
        _session("workspace.read", "editor.selection")
        _write(self.descriptor, dict(v=1, id=self.id, pid=os.getpid(), inbox=self.inbox.name,
                                     plugin=self.plugin, editor=self.origin or False,
                                     scope=self.scope, cwd=_canonical(Path.cwd()), project=self.project,
                                     title=self.title, ready=True, updatedAt=int(time.time() * 1000)))
        self.next_update = time.monotonic() + 2

    def __enter__(self):
        if self.descriptor.exists():
            raise RuntimeError("This pane already has a draft receiver")
        self.inbox.mkdir(mode=0o700)
        try:
            self._announce()
        except Exception:
            self.inbox.rmdir()
            raise
        return self

    def receive(self, timeout: float = 10, *, accept=None) -> Selection | None:
        """Optionally validate and append a selection before acknowledging delivery."""
        deadline = time.monotonic() + timeout
        while True:
            if time.monotonic() >= self.next_update:
                self._announce()
            for path in self.inbox.glob("*.json"):
                if not _NONCE.fullmatch(path.stem):
                    continue
                grant = _session("workspace.read", "editor.selection")
                value = _read(path)
                result = None
                try:
                    if (value and value["v"] == 1 and value["target"] == self.id and value["id"] == path.stem
                            and abs(time.time()*1000 - value["createdAt"]) < 15000
                            and any(t.id == value["sender"] and t.root == self.project
                                    for t in _targets(*grant))):
                        result = _selection(value, value["sender"])
                except (OSError, KeyError, TypeError, ValueError, IndexError):
                    pass
                if result is not None and accept is not None and not accept(result):
                    result = None
                path.unlink(missing_ok=True)
                _write(self.inbox / f"{path.stem}.ack.json",
                       dict(v=1, id=path.stem, ok=result is not None, error=None if result else "Invalid selection or draft full"))
                if result is not None:
                    return result
            remaining = deadline - time.monotonic()
            if remaining <= 0:
                return None
            time.sleep(min(0.05, remaining))

    def __exit__(self, *args):
        if (_read(self.descriptor) or {}).get("id") == self.id:
            self.descriptor.unlink(missing_ok=True)
        # Give a waiting sender time to consume its acknowledgement.
        deadline = time.monotonic() + 0.5
        while any(self.inbox.glob("*.ack.json")) and time.monotonic() < deadline:
            time.sleep(0.05)
        for path in self.inbox.iterdir():
            if re.fullmatch(r"[a-f0-9]{32}(?:\.ack)?\.json", path.name):
                path.unlink(missing_ok=True)
        self.inbox.rmdir()


editor = _Editor()
workspace = _Workspace()
