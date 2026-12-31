"""Lumen Pi: the terminal owns the pane, Pi owns the model, tools and sessions."""
from __future__ import annotations

import argparse
import json
import os
import queue
import re
import shutil
import subprocess
import sys
import time

import client
import keys
import lumen
import lumen_tui
from view import MAX_ANSWER, MAX_DRAFT, View, blocks, clean, references


def text_of(message):
    content = message.get("content", "")
    if isinstance(content, str):
        return content
    return "".join(p.get("text", "") for p in content if p.get("type") == "text")


class App:
    def __init__(self, rpc, view, inbox, agent):
        self.rpc, self.view, self.inbox, self.agent = rpc, view, inbox, agent
        self.busy = self.ready = self.done = False
        self.history_loaded = False
        self.model = "Pi"
        self.notice = self.draft = self.stream = ""
        self.pos = self.serial = 0
        self.answers = {}
        self.ticket = self.saved = None
        self.choices, self.index = [], 0
        self.started = time.monotonic()
        self.exit_at = 0
        self.submitting = None
        self.rpc.send("get_state")
        self.rpc.send("get_messages")

    def insert(self, text):
        text = clean(text)
        if len(text.encode()) + len(self.draft.encode()) > MAX_DRAFT:
            self.notice = "草稿超过 128 KiB，未添加"
            return False
        self.draft = self.draft[:self.pos] + text + self.draft[self.pos:]
        self.pos += len(text)
        return True

    def accept(self, selection):
        location = (f"{selection.file} L{selection.start_line}:C{selection.start_column}"
                    f"-L{selection.end_line}:C{selection.end_column}")
        source = selection.text
        longest = max((len(m[0]) for m in re.finditer(r"\x60+", source)), default=0)
        fence = "\x60" * max(3, longest+1)
        before = self.pos
        self.pos = len(self.draft)
        if not self.insert(f"\n{location}\n{fence}\n{source}\n{fence}\n"):
            self.pos = before
            return False
        self.notice = "已追加 Neovim 选区 · 尚未发送"
        return True

    def pick(self, items, title):
        if not items:
            self.notice = "没有可用目标 · 请检查同一工程的 Neovim 窗格或模型配置"
            return
        self.choices = items
        self.index = 0
        self.notice = title + "   ↑ ↓ 选择   Enter 确认   Esc 取消"

    def jump(self):
        if self.busy:
            self.notice = "请等待回复完成"
            return
        visible = list(dict.fromkeys(r.block.answer for r in reversed(self.view.visible) if r.block.answer))
        items = []
        for i in visible:
            for link in references(self.answers.get(i, ""), self.inbox.project):
                items.append((f"{link[0]}:{link[1]}:{link[2]}", ("file", link)))
        if not items:
            self.notice = "当前回复没有工程内文件引用 · 例如 src/report.md:3:5"
            return
        self.pick(items, "Jump to Neovim")

    def choose(self):
        action, data = self.choices[self.index][1]
        self.choices, self.notice = [], ""
        if action == "model":
            self.rpc.send("set_model", provider=data[0], modelId=data[1])
            return
        if action == "file":
            targets = lumen.editor.instances()
            if len(targets) != 1:
                self.pick([(f"{t.file or t.root} · {t.id[:6]}", ("editor", (data, t.id)))
                           for t in targets], "选择 Neovim")
                return
            link, target = data, targets[0].id
        else:
            link, target = data
        self.ticket = lumen.editor.jump(link[0], line=link[1], column=link[2], target=target)
        self.saved = self.view.anchor

    def submit(self):
        message = self.draft.strip()
        if not message:
            return
        if message in ("/quit", "/exit"):
            self.done = True
            return
        if not self.ready or not self.history_loaded or self.busy:
            self.notice = "Pi 正在处理，草稿已保留"
            return
        if message == "/new":
            self.rpc.send("new_session")
            self.ready = False
            self.started = time.monotonic()
        elif message == "/model":
            self.rpc.send("get_available_models")
        elif message == "/help":
            self.view.add("note", "Alt+O / Ctrl+O  跳转可见回复中的文件引用\n"
                          "Space c o c  从 Neovim 追加选区   Space c o r  返回\n"
                          "Ctrl+J / Shift+Enter  换行   Ctrl+U 清空草稿   Esc 中止\n"
                          "/model 切换模型   /new 新会话   /quit 返回 Shell")
        else:
            self.rpc.send("prompt", message=message)
            self.busy = True
            self.submitting = self.draft
        self.view.anchor = None
        self.draft, self.pos = "", 0

    def key(self, key, text):
        if key not in ("cancel", "quit"):
            self.exit_at = 0
        if self.choices:
            if key in ("up", "wheelup", "down", "wheeldown"):
                self.index = (self.index + (-1 if key.endswith("up") else 1)) % len(self.choices)
            elif key == "send":
                self.choose()
            elif key in ("cancel", "escape", "quit"):
                self.choices, self.notice = [], ""
            return
        self.notice = ""
        if key == "text":
            self.insert(text)
        elif key == "newline":
            self.insert("\n")
        elif key == "send":
            self.submit()
        elif key == "jump":
            self.jump()
        elif key == "clear":
            self.draft, self.pos = "", 0
        elif key in ("cancel", "quit", "escape"):
            if self.busy:
                self.rpc.send("abort")
                self.notice = "正在停止…"
            elif key != "escape":
                if self.draft and time.monotonic() > self.exit_at:
                    self.exit_at = time.monotonic() + 3
                    self.notice = "草稿未发送 · 3 秒内再按一次退出"
                else:
                    self.done = True
        elif key == "backspace" and self.pos:
            self.pos -= 1
            self.draft = self.draft[:self.pos] + self.draft[self.pos+1:]
        elif key == "delete":
            self.draft = self.draft[:self.pos] + self.draft[self.pos+1:]
        elif key == "home":
            self.pos = 0
        elif key == "end":
            self.pos = len(self.draft)
        elif key == "left":
            self.pos = max(0, self.pos-1)
        elif key == "right":
            self.pos = min(len(self.draft), self.pos+1)
        elif key in ("up", "down", "pageup", "pagedown", "wheelup", "wheeldown"):
            step = max(1, self.view.height-2) if key.startswith("page") else 3
            self.view.scroll(-step if key.endswith("up") else step)

    def message(self, msg):
        role = msg.get("role")
        if role not in ("user", "assistant"):
            return
        text = clean(text_of(msg))
        if len(text) > MAX_ANSWER:
            text = text[:MAX_ANSWER] + "\n… 过长内容已截断，完整内容见 Pi 会话"
        if role == "user":
            self.view.add("user", "› " + text)
            return
        self.stream = ""
        if text:
            self.serial += 1
            self.answers[self.serial] = text
            self.view.add("label", "π  " + self.model, self.serial)
            for kind, source in blocks(text):
                self.view.add(kind, source, self.serial)
            visible = {b.answer for b in self.view.history}
            self.answers = {k: v for k, v in self.answers.items() if k in visible}
        if msg.get("stopReason") == "error":
            self.view.add("note", "Pi · " + str(msg.get("errorMessage", "模型调用失败"))[:700])

    def response(self, event):
        cmd, data = event["command"], event.get("data") or {}
        if not event.get("success"):
            if cmd in ("get_state", "get_messages"):
                raise RuntimeError(event.get("error", "Pi 无法读取会话"))
            self.notice = clean(event.get("error", "Pi 操作失败"))
            if cmd == "prompt":
                self.busy = False
                if self.submitting:
                    self.pos = 0
                    self.insert(self.submitting)
                    self.submitting = None
            if cmd == "new_session":
                self.ready = True
            return
        if cmd == "prompt":
            self.submitting = None
            if data.get("disposition") == "handled":
                self.busy = False
        elif cmd == "get_messages":
            self.history_loaded = True
            history = data.get("messages", [])
            if len(history) > 120:
                self.view.add("note", "已恢复最近 120 条消息")
            for message in history[-120:]:
                self.message(message)
        elif cmd == "new_session":
            if not data.get("cancelled"):
                self.view.history.clear()
                self.view.count = 0
                self.answers.clear()
                self.ticket = self.saved = self.view.anchor = None
            self.rpc.send("get_state")
        elif cmd in ("get_state", "set_model"):
            self.ready = True
            # set_model returns the model itself. get_state wraps it.
            model = data if cmd == "set_model" else data.get("model") or {}
            self.model = clean(model.get("name") or model.get("id") or "未配置模型")
            if not model:
                self.notice = "运行 lumen plugin run pi --login 登录，或配置 Pi 的 models.json"
        elif cmd == "get_available_models":
            self.pick([(str(m["provider"]) + "/" + str(m["id"]), ("model", (m["provider"], m["id"])))
                       for m in data.get("models", [])], "Pi 模型")

    def event(self, e):
        kind = e["type"]
        if kind == "response":
            self.response(e)
        elif kind == "message_update":
            delta = e.get("assistantMessageEvent", {})
            if delta.get("type") == "text_delta":
                self.stream = (self.stream + clean(delta["delta"]))[-MAX_ANSWER:]
        elif kind == "message_end":
            self.message(e["message"])
        elif kind == "tool_execution_start":
            self.view.add("note", "  ⋯ " + str(e["toolName"]))
        elif kind == "tool_execution_end":
            self.view.add("note", "  " + ("失败" if e.get("isError") else "完成") + " · " + str(e["toolName"]))
        elif kind == "agent_settled":
            self.busy = False
            self.notice = "已停止" if e.get("aborted") else ""
        elif kind == "disconnected":
            raise RuntimeError(e["error"])

    def run(self, chunks):
        reader = keys.Input()
        dirty = True
        size = None
        poll = 0
        while not self.done:
            now = time.monotonic()
            if (not self.ready or not self.history_loaded) and now - self.started > 35:
                raise TimeoutError("Pi 启动超时，请检查模型和网络")
            for _ in range(64):
                event = self.rpc.next()
                if event is None:
                    break
                self.event(event)
                dirty = True
            if now >= poll:
                poll = now + 0.12
                accepted = self.inbox.receive(0, accept=self.accept)
                if accepted or self.notice.startswith("草稿超过"):
                    dirty = True
                if self.ticket and lumen.editor.returned(self.ticket):
                    self.view.anchor = self.saved
                    self.notice = "已返回原回复"
                    self.ticket = self.saved = None
                    dirty = True
            current = shutil.get_terminal_size()
            if self.view.renderer.poll() or dirty or size != current:
                size = current
                keys.output(self.view.draw(self, size))
                dirty = False
            try:
                chunk = chunks.get(timeout=0.016 if self.busy else 0.03)
            except queue.Empty:
                chunk = ""
            if chunk is None:
                break
            for action, value in reader.feed(chunk):
                try:
                    self.key(action, value)
                except (LookupError, ValueError, RuntimeError, OSError) as exc:
                    self.notice = clean(exc)
                dirty = True
                if self.done:
                    break


def main():
    parser = argparse.ArgumentParser(description="Lumen Pi · agent client")
    parser.add_argument("--model", default=json.loads(os.getenv("LUMEN_PLUGIN_SETTINGS", "{}")).get("model"))
    parser.add_argument("--agent", action="store_true", help="Enable Pi edit, write and shell tools")
    group = parser.add_mutually_exclusive_group()
    group.add_argument("--setup", action="store_true")
    group.add_argument("--login", action="store_true")
    group.add_argument("--no-session", dest="ephemeral", action="store_true")
    group.add_argument("--continue", dest="resume", action="store_true")
    args = parser.parse_args()
    if args.setup:
        client.setup()
        return 0
    if args.login:
        print("在 Pi 中输入 /login 登录，完成后输入 /quit 返回 Lumen。")
        return subprocess.call([*client.engine(), "--no-extensions", "--no-mcp", "--no-tools",
                                "--no-session", "--offline"], env=client.environment())
    if not sys.stdin.isatty() or not sys.stdout.isatty():
        raise RuntimeError("请在 Lumen 窗格中启动")
    with lumen.editor.draft("Pi · " + str(os.getpid())) as inbox:
        # The menu/shortcut can launch outside the editor's current directory.
        if inbox.origin:
            os.chdir(inbox.project)
        with client.RPC(client.command(args)) as rpc, lumen_tui.Renderer(inbox.project) as renderer:
            with keys.terminal() as chunks:
                App(rpc, View(renderer), inbox, args.agent).run(chunks)
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (RuntimeError, ValueError, OSError, subprocess.SubprocessError) as exc:
        print("Pi · " + clean(exc), file=sys.stderr)
        sys.exit(1)
