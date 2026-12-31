"""No model account. Set LUMEN_PLUGIN_DATA to an isolated --setup install for live RPC."""
import argparse
import io
import json
import os
from pathlib import Path
import sys
import tempfile
import threading
import time
import unittest
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.dont_write_bytecode = True
sys.path[:0] = [str(ROOT / "integrations/sdk"), str(ROOT / "examples/plugins/pi")]
import client
import keys
import main
import view


class TestClient(unittest.TestCase):
    def test_framing(self):
        value = {"type": "message_end", "text": "中文\u2028α\u2029β"}
        data = (json.dumps(value, ensure_ascii=False) + "\r\n").encode()
        self.assertEqual(client.record(io.BytesIO(data)), value)
        for bad in (b"[]\n", b"{}\n", data[:-1], b"x"*(client.LIMIT+1)):
            with self.assertRaises(ValueError):
                client.record(io.BytesIO(bad))

    def test_paste_is_never_a_command(self):
        payload = "选区\r\n/quit\r\n\x1b]777;lumen;bad\a"
        raw = keys.PASTE + payload + keys.END + "\x1bo\x1b[5~\x1b[<65;3;1M"
        for i in range(len(raw)+1):
            reader = keys.Input()
            events = [*reader.feed(raw[:i]), *reader.feed(raw[i:])]
            self.assertEqual(events, [("text", payload.replace("\r\n", "\n")),
                                      ("jump", ""), ("pageup", ""), ("wheeldown", "")])
        self.assertNotIn("\x1b", view.clean(payload))
        self.assertNotIn(chr(0x100001), view.clean(chr(0x100001)))

    def test_selection_and_busy(self):
        from unittest.mock import Mock
        draft = Mock(file="paper.tex", text="中文\n第二行", start_line=2, start_column=3, end_line=3, end_column=4)
        rpc = Mock()
        app = main.App(rpc, view.View(None), None, False)
        app.ready = app.history_loaded = True
        app.insert("KEEP")
        self.assertTrue(app.accept(draft))
        self.assertIn("KEEP\npaper.tex L2:C3-L3:C4", app.draft)
        self.assertEqual(rpc.send.call_count, 2)
        app.submit()
        self.assertTrue(app.busy)
        self.assertIn(draft.text, rpc.send.call_args.kwargs["message"])
        app.accept(draft)
        app.submit()
        app.event({"type": "agent_end"})
        self.assertTrue(app.busy)
        self.assertEqual(rpc.send.call_count, 3)
        app.event({"type": "agent_settled"})
        self.assertFalse(app.busy)
        self.assertIn("中文", app.draft)
        draft.text = "X" * view.MAX_DRAFT
        self.assertFalse(app.accept(draft))

    def test_references(self):
        with tempfile.TemporaryDirectory() as tmp:
            project = Path(tmp) / "paper"
            project.mkdir()
            (project / "章节 1.tex").touch()
            (Path(tmp) / "private.md").touch()
            refs = view.references("\x60章节 1.tex:8:4\x60 [ref](章节%201.tex#L8C4) "
                                   "../private.md:1 https://example.org/a:22 \x60章节 1.tex:0\x60", project)
            self.assertEqual(refs, [("章节 1.tex", 8, 4)])

    def test_layout(self):
        fence = "\x60"*3
        md = (r"中文 $x^2$" + "\n$$\nx=2\n$$\n|x|y|\n|---|---|\n|1|2|\n" +
              fence + "python\n![ignore](a.png)\n" + fence + "\n![photo](figure.png)")
        self.assertEqual([k for k, _ in view.blocks(md)], ["paragraph", "math", "table", "code", "image"])
        self.assertEqual(view.wrap("ab中文c", 4), [(0, "ab中"), (3, "文c")])
        self.assertEqual(view.cut("A中文", 4), "A中")
        from lumen_tui import Renderer
        instance = Renderer.__new__(Renderer)
        instance.project = ROOT.resolve()
        for path in ("https://example.org/figure.png", "//server/share", "../secret.png", "README.md"):
            with self.assertRaises(ValueError):
                instance.local_image(path)

    def test_child_env(self):
        with patch.dict(os.environ, LUMEN_PLUGIN_SESSION="private", LUMEN_MEDIA_DIR="private"):
            self.assertFalse(any(key.upper().startswith("LUMEN_") for key in client.environment()))


class Provider(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_POST(self):
        body = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        self.server.calls.append(body)
        self.send_response(200)
        self.send_header("Content-Type", "text/event-stream")
        self.end_headers()
        text = str(body["messages"][-1])
        slow = "SLOW_TEST" in text
        write = "TEST_WRITE" in text
        tool = "CALL_TOOL" in text or write
        if tool:
            chunks = [{"role":"assistant", "tool_calls":[{"index":0,"id":"call_1","type":"function",
                       "function":{"name":"write" if write else "read","arguments":json.dumps(
                           {"path":"new.txt","content":"AGENT_OK"} if write else {"path":"hello.txt"})}}]}]
        else:
            chunks = [{"content": t} for t in (["slow"] * 80 if slow else ["中文", " streaming", " $x^2$"])]
        try:
            for chunk in chunks + [{}]:
                payload = {"id":"demo", "object":"chat.completion.chunk", "created":1, "model":"fixture",
                           "choices":[{"index":0, "delta":chunk,
                                       "finish_reason":None if chunk else ("tool_calls" if tool else "stop")}]}
                self.wfile.write(("data: " + json.dumps(payload) + "\n\n").encode())
                if slow:
                    time.sleep(0.1)
            self.wfile.write(b"data: [DONE]\n\n")
        except (BrokenPipeError, ConnectionResetError, ConnectionAbortedError):
            pass


@unittest.skipUnless(os.getenv("LUMEN_PLUGIN_DATA"), "requires Pi installed with --setup")
class TestLive(unittest.TestCase):
    def collect(self, rpc, predicate, timeout=15):
        events = []
        until = time.monotonic() + timeout
        while time.monotonic() < until:
            event = rpc.next(0.2)
            if event:
                events.append(event)
                self.assertNotEqual(event["type"], "disconnected")
                if predicate(event):
                    return events
        self.fail(str([(e["type"],e.get("command"),e.get("error")) for e in events])[:500])

    def test_tool_cancel_restart(self):
        server = ThreadingHTTPServer(("127.0.0.1", 0), Provider)
        server.calls = []
        threading.Thread(target=server.serve_forever, daemon=True).start()
        self.addCleanup(server.server_close)
        self.addCleanup(server.shutdown)
        before = Path.cwd()
        with tempfile.TemporaryDirectory() as tmp, patch.dict(os.environ, PI_CODING_AGENT_DIR=tmp,
                NO_PROXY="localhost,127.0.0.1", PI_OFFLINE="1"):
            os.chdir(tmp)
            try:
                Path("hello.txt").write_text("TOOL_OK")
                Path("models.json").write_text(json.dumps({"providers": {"lumen-fixture":{
                    "baseUrl": f"http://127.0.0.1:{server.server_port}/v1",
                    "api": "openai-completions", "apiKey": "local-only", "models":[{"id":"fixture"}]}}}))
                options = argparse.Namespace(model="lumen-fixture/fixture", resume=False, ephemeral=False, agent=False)
                with client.RPC(client.command(options)) as rpc:
                    rpc.send("get_state")
                    state = self.collect(rpc, lambda e: e.get("command") == "get_state")[-1]
                    self.assertEqual(state["data"]["model"]["id"], "fixture")
                    rpc.send("prompt", message="CALL_TOOL")
                    finished = self.collect(rpc, lambda e: e["type"] == "agent_settled")
                    self.assertTrue(any(e["type"] == "tool_execution_end" and not e.get("isError") for e in finished))
                    self.assertIn("TOOL_OK", str(server.calls[-1]["messages"]))
                    names = {t["function"]["name"] for t in server.calls[0]["tools"]}
                    self.assertIn("read", names)
                    self.assertFalse(names & {"bash", "edit", "write"})
                    self.assertTrue(any("中文" in str(e) for e in finished if e["type"] == "message_update"))
                    rpc.send("prompt", message="SLOW_TEST")
                    self.collect(rpc, lambda e: e["type"] == "message_update")
                    rpc.send("abort")
                    result = self.collect(rpc, lambda e: e["type"] == "agent_settled")
                    self.assertTrue(result[-1].get("aborted"))
                self.assertIsNotNone(rpc.process.poll())
                options.resume = True
                with client.RPC(client.command(options)) as rpc:
                    rpc.send("get_messages")
                    restored = self.collect(rpc, lambda e: e.get("command") == "get_messages")[-1]
                    self.assertIn("TOOL_OK", str(restored["data"]["messages"]))
                    rpc.send("new_session")
                    self.collect(rpc, lambda e: e.get("command") == "new_session")
                    rpc.send("get_messages")
                    fresh = self.collect(rpc, lambda e: e.get("command") == "get_messages")[-1]
                    self.assertEqual(fresh["data"]["messages"], [])
                options.agent, options.resume, options.ephemeral = True, False, True
                with client.RPC(client.command(options)) as rpc:
                    rpc.send("get_available_models")
                    offered = self.collect(rpc, lambda e: e.get("command") == "get_available_models")[-1]
                    self.assertTrue(any(m["id"] == "fixture" for m in offered["data"]["models"]))
                    rpc.send("set_model", provider="lumen-fixture", modelId="fixture")
                    changed = self.collect(rpc, lambda e: e.get("command") == "set_model")[-1]
                    self.assertEqual(changed["data"]["id"], "fixture")
                    from unittest.mock import Mock
                    app = main.App(Mock(), view.View(None), None, True)
                    app.response(changed)
                    self.assertEqual(app.model, changed["data"].get("name") or "fixture")
                    self.assertNotIn("未配置", app.model)
                    rpc.send("prompt", message="TEST_WRITE")
                    result = self.collect(rpc, lambda e: e["type"] == "agent_settled")
                    self.assertTrue(any(e["type"] == "tool_execution_end" and not e.get("isError") for e in result))
                    self.assertEqual(Path("new.txt").read_text(), "AGENT_OK")
                    self.assertEqual(Path("hello.txt").read_text(), "TOOL_OK")
            finally:
                os.chdir(before)


if __name__ == "__main__":
    unittest.main(verbosity=2)
