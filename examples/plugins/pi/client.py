"""Pi RPC transport. Use a real local Pi installation, never a shared daemon."""
from __future__ import annotations

import json
import os
from pathlib import Path
import queue
import shutil
import subprocess
import tempfile
import threading

HERE = Path(__file__).resolve().parent
PACKAGE = "@earendil-works/pi-coding-agent"
VERSION = json.loads((HERE / "package.json").read_bytes())["dependencies"][PACKAGE]
CLI = Path("node_modules") / PACKAGE / "dist/bundle/cli.js"
HIDDEN = getattr(subprocess, "CREATE_NO_WINDOW", 0)
LIMIT = 8 << 20


def environment():
    # Never pass Lumen's IPC grants or the SDK module path into model tools.
    return {k: v for k, v in os.environ.items()
            if not k.upper().startswith("LUMEN_") and k.upper() != "PYTHONPATH"}


def node():
    binary = next((p for d in os.get_exec_path() if os.path.isabs(d)
                   if (p := Path(d) / ("node.exe" if os.name == "nt" else "node")).is_file()), None)
    if not binary:
        raise RuntimeError("请先安装 Node.js 22.19+ 和 npm")
    version = subprocess.check_output([binary, "-v"], timeout=5, env=environment()).decode()
    if tuple(map(int, version.strip().lstrip("v").split(".")[:2])) < (22, 19):
        raise RuntimeError("Pi 需要 Node.js 22.19 或更高版本")
    return binary


def runtime():
    return Path(os.environ["LUMEN_PLUGIN_DATA"]) / ("engine-" + VERSION)


def setup():
    """Only --setup may download. Never run npm ci over an active installation."""
    binary = node()
    dest = runtime()
    if not dest.exists():
        if os.name == "nt":
            npm = [binary, binary.parent / "node_modules/npm/bin/npm-cli.js"]
        else:
            npm = [binary.parent / "npm"]
        with tempfile.TemporaryDirectory(dir=dest.parent, prefix="setup-") as stage:
            for name in ("package.json", "package-lock.json"):
                shutil.copyfile(HERE / name, Path(stage) / name)
            subprocess.run([*npm, "ci", "--ignore-scripts", "--no-audit", "--no-fund", "--omit=dev"],
                           cwd=stage, env=environment(), check=True, timeout=300)
            verify(binary, Path(stage) / CLI)
            Path(stage).rename(dest)
    verify(binary, dest / CLI)
    print(f"Pi {VERSION} 已就绪。运行 lumen plugin run pi，登录用 lumen plugin run pi --login")


def verify(binary, cli):
    version = subprocess.check_output([binary, cli, "--version"], env=environment(), timeout=20).decode().strip()
    if version != VERSION:
        raise RuntimeError(f"需要 Pi {VERSION}，请检查安装目录")


def engine():
    cli = runtime() / CLI
    if not cli.is_file():
        raise RuntimeError("首次使用请先运行 lumen plugin run pi --setup")
    return [node(), cli]


def command(args):
    flags = ["--mode", "rpc", "--no-extensions", "--no-mcp", "--offline"]
    if not args.agent:
        flags += ["--tools", "read,grep,find,ls"]
    if args.model:
        flags += ["--model", args.model]
    if args.ephemeral:
        flags.append("--no-session")
    if args.resume:
        flags.append("--continue")
    return [*engine(), *flags]


def record(stream):
    # Pi uses LF, not splitlines() (which would also split U+2028 in answers).
    line = stream.readline(LIMIT + 1)
    if not line:
        raise EOFError("Pi 已退出。请检查模型和启动参数")
    if len(line) > LIMIT or not line.endswith(b"\n"):
        raise ValueError("Pi 响应过长或不完整")
    value = json.loads(line)
    if not isinstance(value, dict) or not isinstance(value.get("type"), str):
        raise ValueError("Pi RPC 响应格式错误")
    return value


class RPC:
    def __init__(self, argv):
        self.events = queue.Queue(maxsize=256)
        self.closed = threading.Event()
        self.pending = {}
        self.serial = 0
        self.process = subprocess.Popen(argv, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                        stderr=subprocess.DEVNULL, env=environment(), creationflags=HIDDEN)
        self.reader = threading.Thread(target=self.read, daemon=True)
        self.reader.start()

    def read(self):
        while not self.closed.is_set():
            try:
                event = record(self.process.stdout)
            except (EOFError, ValueError, RecursionError, OSError) as exc:
                event = {"type": "disconnected", "error": str(exc)}
            while not self.closed.is_set():
                try:
                    self.events.put(event, timeout=0.2)
                    break
                except queue.Full:
                    pass
            if event["type"] == "disconnected":
                return

    def send(self, kind, **options):
        if len(self.pending) >= 32:
            raise RuntimeError("Pi 等待响应的命令过多")
        self.serial += 1
        key = str(self.serial)
        self.write({"type": kind, "id": key, **options})
        self.pending[key] = kind

    def write(self, value):
        self.process.stdin.write(json.dumps(value, ensure_ascii=False).encode() + b"\n")
        self.process.stdin.flush()

    def next(self, timeout=0):
        try:
            event = self.events.get(timeout=timeout)
        except queue.Empty:
            return None
        if event["type"] == "response":
            key = event.get("id")
            if key not in self.pending or self.pending[key] != event.get("command"):
                return {"type": "ignored"}
            del self.pending[key]
        if event["type"] == "extension_ui_request" and event.get("method") in ("confirm", "select", "input", "editor"):
            self.write({"type": "extension_ui_response", "id": event["id"], "cancelled": True})
        return event

    def __enter__(self):
        return self

    def __exit__(self, *exc):
        self.closed.set()
        try:
            self.process.stdin.close()
        except OSError:
            pass
        try:
            self.process.wait(timeout=2)
        except subprocess.TimeoutExpired:
            self.process.kill()
            self.process.wait()
        self.reader.join(timeout=1)
        self.process.stdout.close()
