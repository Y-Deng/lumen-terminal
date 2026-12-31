"""Run with Python 3.10+ and Neovim 0.12.6. No Lumen GUI or account required."""
import contextlib
import importlib.util
import json
import os
from pathlib import Path
import secrets
import shutil
import subprocess
import sys
import tempfile
import time
import unittest
from unittest.mock import patch

sys.dont_write_bytecode = True
ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "integrations/sdk"))
import lumen
import lumen_editor as bridge

SPEC = importlib.util.spec_from_file_location("science", ROOT / "examples/plugins/science/main.py")
science = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(science)


def wait_for(path):
    deadline = time.monotonic() + 5
    while not path.exists():
        if time.monotonic() >= deadline:
            raise TimeoutError(path.name)
        time.sleep(0.025)


@contextlib.contextmanager
def editor(root, pane, scope, mode="normal"):
    home = root / ("lumen-preview-" + pane)
    home.mkdir()
    env = dict(os.environ, LUMEN_MEDIA_DIR=str(home), LUMEN_EDITOR_SCOPE=scope,
               LUMEN_TEST_NAV=mode,
               TERM_PROGRAM="LumenIced", LUMEN_EDITOR_SOURCE=str(ROOT / "integrations/nvim/editor.lua"))
    env.pop("LUMEN_NAV_TOKEN", None)
    if mode != "legacy":
        marker = secrets.token_hex(16)
        (home / ".navigation").write_text(marker)
        if mode != "broken":
            env["LUMEN_NAV_TOKEN"] = marker
    command = [os.getenv("LUMEN_TEST_NVIM") or shutil.which("nvim"), "--headless", "-u", "NONE", "-i", "NONE", "-n",
               "-l", str(Path(__file__).with_name("fixture.lua").resolve())]
    child = subprocess.Popen(command, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                             env=env, cwd=root / "project" / "src")
    try:
        wait_for(home / "ready")
        yield home
    finally:
        (home / "stop").touch()
        try:
            stdout = child.communicate(timeout=5)[0]
        except subprocess.TimeoutExpired:
            child.kill()
            child.wait()
            raise
        if child.returncode:
            raise AssertionError(stdout.decode(errors="replace"))


class TestPlugin(unittest.TestCase):
    def test_science(self):
        self.assertEqual(science.summary("2,4，6\n8"), r"n=4,\quad \bar{x}=5,\quad s=2.58199")
        for bad in ("", "x", "2", "2 3 NaN", "1 inf", "1 2;os.exit()", "1 " * 5000):
            with self.assertRaises(ValueError):
                science.summary(bad)

    def test_project_markers(self):
        with tempfile.TemporaryDirectory() as path:
            root = Path(path)
            (root / ".git").mkdir()
            sub = root / "child"
            sub.mkdir()
            (sub / ".latexmkrc").touch()
            self.assertEqual(bridge._root(sub), bridge._canonical(root))
            (sub / ".git").write_text("gitdir: worktree")
            self.assertEqual(bridge._root(sub), bridge._canonical(sub))

    def test_without_grant(self):
        with patch.dict(os.environ, LUMEN_PLUGIN_SESSION=""):
            with self.assertRaises(PermissionError):
                lumen.editor.selection()

    def test_legacy_cannot_bypass_permissions(self):
        with tempfile.TemporaryDirectory() as path:
            root = Path(path)
            src = root / "project" / "src"
            src.mkdir(parents=True)
            for mode in ("legacy", "broken", "current"):
                with self.subTest(mode=mode), editor(root, mode, "test", mode) as home:
                    d = bridge._read(home / "nvim-editor.json")
                    inbox = home / d["inbox"]
                    for extra in ({}, {"plugin": None}, {"method": None}, {"session": ""}):
                        ticket = secrets.token_hex(16)
                        request = dict(v=1, target=d["id"], id=ticket, cwd=d["cwd"],
                                       createdAt=int(time.time() * 1000), selection="object",
                                       action="register", source="legacy", **extra)
                        bridge._write(inbox / f"{ticket}.json", request)
                        ack = inbox / f"{ticket}.ack.json"
                        wait_for(ack)
                        self.assertEqual(bridge._read(ack)["ok"], mode == "legacy" and not extra)

    @unittest.skipUnless(shutil.which("node"), "Requires Node 24 to load the actual Lcode adapter")
    def test_lcode_protocol(self):
        node = shutil.which("node")
        version = subprocess.check_output([node, "--version"], text=True, timeout=5)
        if int(version.lstrip("v").split(".")[0]) < 24:
            self.skipTest("Node 24+ is required to import the TypeScript module directly")
        with tempfile.TemporaryDirectory() as path:
            root = Path(path)
            cwd = root / "project" / "tools"
            src = root / "project" / "src"
            media = root / "lumen-preview-lcode"
            for folder in cwd, src, media:
                folder.mkdir(parents=True)
            (src.parent / ".lumen-root").touch()
            (src / "other.tex").write_text("first\n中文 end", encoding="utf8")
            scope = str(os.getpid())
            with editor(root, "nvim", scope) as home:
                env = dict(os.environ, LUMEN_MEDIA_DIR=str(media), LUMEN_EDITOR_SCOPE=scope)
                script = Path(__file__).with_name("lcode.mjs").resolve()
                subprocess.run([node, str(script), str(home)], cwd=cwd, env=env, check=True, timeout=20)
                self.assertEqual(list(media.iterdir()), [])

    def test_media_scope(self):
        with tempfile.TemporaryDirectory() as path:
            root = Path(path)
            project = root / "project"
            media = root / "lumen-preview-m"
            media.mkdir()
            project.mkdir()
            figure = project / "plot.pdf"
            figure.touch()
            outside = root / "out.pdf"
            outside.touch()
            env = dict(LUMEN_MEDIA_DIR=str(media), LUMEN_PLUGIN_ID="figure", LUMEN_EDITOR_SCOPE="1",
                       LUMEN_PLUGIN_SESSION="f"*32, LUMEN_PLUGIN_DIR="", LUMEN_PLUGIN_DATA="")
            with patch.dict(os.environ, env), patch.object(lumen, "_call") as call:
                grant = media / ("plugin-" + "f"*32 + ".json")
                value = dict(v=1, id="figure", scope="1", cwd=str(project), permissions=["display"])
                bridge._write(grant, value)
                with self.assertRaises(PermissionError):
                    lumen.display.image(figure)
                value["permissions"].append("workspace.read")
                bridge._write(grant, value)
                with self.assertRaises(PermissionError):
                    lumen.display.image(outside)
                lumen.display.pdf(figure, page=3)
                call.assert_called_once_with("show", str(figure.resolve()), "--page", "3")


    def test_two_clients_scope_stale_origin_and_declined_draft(self):
        """Run two actual draft receivers with separate grants against one real editor."""
        with tempfile.TemporaryDirectory() as path:
            root = Path(path)
            src = root / "project" / "src"
            src.mkdir(parents=True)
            (src.parent / ".lumen-root").touch()
            (src / "data.tex").write_text("saved", encoding="utf8")
            scope = secrets.token_hex(16)

            def client(name):
                media = root / ("lumen-preview-" + name)
                media.mkdir()
                token = secrets.token_hex(16)
                bridge._write(media / f"plugin-{token}.json", dict(
                    v=1, id="pi", scope=scope, pid=os.getpid(), cwd=str(src.parent),
                    permissions=["editor.selection", "workspace.read", "editor.open"]))
                return dict(LUMEN_MEDIA_DIR=str(media), LUMEN_EDITOR_SCOPE=scope,
                            LUMEN_PLUGIN_ID="pi", LUMEN_PLUGIN_SESSION=token)

            first, second = client("first"), client("second")
            with editor(root, "editor", scope) as home, patch.dict(os.environ, first), \
                    lumen.editor.draft("Pi A") as a:
                target = lumen.editor.instances()[0]
                with patch.dict(os.environ, second), lumen.editor.draft("Pi B") as b:
                    (home / "choose").touch()
                    result = b.receive(3)
                    self.assertEqual(result.text, "2, 4, 6, 8")
                    self.assertEqual(result.target, target.id)
                    wait_for(home / "chosen")
                    self.assertEqual((home / "chosen").read_text().strip(), "2 Pi B")
                self.assertIsNone(a.receive(0))
                (home / "send").touch()
                rejected = []
                self.assertIsNone(a.receive(0.5, accept=lambda s: rejected.append(s.text)))
                self.assertEqual(rejected, ["2, 4, 6, 8"])
                for sender, age in ((target.id, 60), ("b" * 32, 0)):
                    key = secrets.token_hex(16)
                    point = dict(line=1, column=1)
                    bridge._write(a.inbox / f"{key}.json", dict(
                        v=1, sender=sender, target=a.id, id=key, file="data.tex",
                        createdAt=(time.time()-age)*1000, modified=False,
                        ranges=[dict(start=point, end=point, text="stale")]))
                    self.assertIsNone(a.receive(0))
                    ack = a.inbox / f"{key}.ack.json"
                    self.assertFalse(bridge._read(ack)["ok"])
                    ack.unlink()
            with editor(root, "neweditor", scope), patch.dict(os.environ, first):
                with self.assertRaises(LookupError):
                    lumen.editor.jump("src/data.tex", target=target.id)

    def test_live(self):
        with tempfile.TemporaryDirectory() as path:
            root = Path(path)
            side = root / "project" / "tools"
            src = root / "project" / "src"
            for cwd in (side, src):
                cwd.mkdir(parents=True)
            (src.parent / ".lumen-root").touch()
            (src / "data.tex").write_text("unchanged", encoding="utf8")
            (src / "other.tex").write_text("line1\n中文 end", encoding="utf8")
            (root / "private").touch()
            media = root / "lumen-preview-plugin"
            media.mkdir()
            scope, token = str(os.getpid()), "a" * 32
            grant = media / f"plugin-{token}.json"
            permissions = ["editor.selection", "workspace.read", "editor.write", "editor.open", "events"]
            authority = dict(v=1, id="science", scope=scope, pid=os.getpid(), cwd=str(side),
                             permissions=permissions, origin=None)
            def authorize(**options):
                bridge._write(grant, dict(authority, **options))
            authorize()
            env = dict(LUMEN_MEDIA_DIR=str(media), LUMEN_PLUGIN_ID="science",
                       LUMEN_EDITOR_SCOPE=scope, LUMEN_PLUGIN_SESSION=token)
            with patch.dict(os.environ, env), editor(root, "one", scope) as first:
                self.assertEqual(len(lumen.editor.instances()), 1)
                with editor(root, "two", scope), self.assertRaises(LookupError):
                    lumen.editor.selection()
                with editor(root, "wrong", scope + "0"):
                    self.assertEqual(len(lumen.editor.instances()), 1)
                authorize(cwd=path)
                with self.assertRaises(LookupError):
                    lumen.editor.selection()
                authorize(cwd=path, origin=first.name)
                selection = lumen.editor.selection()
                self.assertEqual(selection.text, "2, 4, 6, 8")
                self.assertTrue(selection.modified)
                self.assertEqual(selection.start_line, 1)
                self.assertEqual(selection.end_column, 10)
                with patch.object(lumen.display, "math") as show:
                    science.run()
                    show.assert_called_once_with(science.summary(selection.text))
                target = lumen.editor.instances()[0]
                authorize(origin="lumen-preview-other")
                with self.assertRaisesRegex(RuntimeError, "different pane"):
                    bridge._request(target, "register", text="forbidden")
                authorize(cwd=path)
                with self.assertRaisesRegex(RuntimeError, "different project"):
                    bridge._request(target, "register", text="forbidden")
                authorize(permissions=[])
                with self.assertRaises(PermissionError):
                    lumen.editor.register("forbidden")
                with self.assertRaisesRegex(RuntimeError, "editor.write"):
                    bridge._request(target, "register", text="forbidden")
                authorize(pid=0)
                with self.assertRaisesRegex(RuntimeError, "Inactive plugin"):
                    bridge._request(target, "register", text="forbidden")
                authorize()
                with self.assertRaisesRegex(RuntimeError, "outside project"):
                    lumen.editor.open("../private")
                with self.assertRaisesRegex(RuntimeError, "Invalid result"):
                    lumen.editor.register("x" * 65537)
                with self.assertRaises(ValueError):
                    lumen.editor.register("x" * (256 * 1024))
                with self.assertRaisesRegex(RuntimeError, "Invalid position"):
                    lumen.editor.open("src/other.tex", line=0)
                with self.assertRaisesRegex(RuntimeError, "Unknown method"):
                    bridge._request(target, "evaluate", code="quit")
                with self.assertRaisesRegex(RuntimeError, "outside project"):
                    lumen.editor.jump("../private")
                with self.assertRaisesRegex(RuntimeError, "Invalid position"):
                    lumen.editor.jump("src/other.tex", column=-1)
                self.assertFalse((first / "jumped.json").exists())
                (first / "outside").touch()
                wait_for(first / "outside.done")
                self.assertEqual(lumen.editor.instances()[0].file, "")
                with self.assertRaisesRegex(RuntimeError, "outside project"):
                    lumen.workspace.current()
                (first / "restore").touch()
                wait_for(first / "restore.done")
                self.assertTrue(lumen.editor.instances()[0].file.endswith("data.tex"))
                with lumen.editor.draft("Mock draft") as receiver:
                    (first / "send").touch()
                    received = receiver.receive(3)
                    self.assertEqual(received.text, selection.text)
                    self.assertEqual(received.target, target.id)
                self.assertFalse((media / "lcode-editor.json").exists())
                with editor(root, "second", scope):
                    with self.assertRaises(LookupError):
                        lumen.editor.jump("src/other.tex")
                    ticket = lumen.editor.jump("src/other.tex", line=2, column=2, target=target.id)
                    notice = bridge._read(first / "jumped.json")
                    self.assertEqual((notice["origin"], notice["cursor"], notice["ticket"]),
                                     (media.name, [2, 3], ticket))
                    self.assertFalse(lumen.editor.returned(ticket))
                    bridge._write(media / "lcode-return.json", dict(ticket=ticket))
                    self.assertFalse(lumen.editor.returned("b" * 32))
                    self.assertTrue(lumen.editor.returned(ticket))
                    self.assertFalse(lumen.editor.returned(ticket))
                    (first / "restore.done").unlink()
                    (first / "restore").touch()
                    wait_for(first / "restore.done")
                with lumen.editor.subscribe("editor.opened") as events:
                    lumen.editor.open("src/other.tex", line=2, column=3)
                    self.assertTrue(events.next(2)["file"].endswith("other.tex"))
                cursor = lumen.workspace.current()
                self.assertEqual((cursor["line"], cursor["column"], cursor["byteColumn"]), (2, 3, 7))
                with self.assertRaisesRegex(RuntimeError, "Select text"):
                    lumen.editor.selection()
                with lumen.editor.subscribe("editor.saved") as events:
                    (first / "save").touch()
                    self.assertEqual(events.next(2)["seq"], 1)
                    self.assertIsNone(events.next(0.15))
                with contextlib.ExitStack() as stack:
                    for _ in range(8):
                        stack.enter_context(lumen.editor.subscribe("editor.saved"))
                    with self.assertRaisesRegex(RuntimeError, "Too many subscribers"):
                        stack.enter_context(lumen.editor.subscribe("editor.opened"))
                times = []
                for _ in range(100):
                    start = time.perf_counter()
                    self.assertEqual(lumen.editor.selection(current_line=True).text, "中文 end")
                    times.append((time.perf_counter() - start) * 1000)
                print("100 selection requests (ms), P50/P95/P99",
                      [round(sorted(times)[index], 2) for index in (49, 94, 98)])
                lumen.editor.scratch("literal text\nvim: fake")
                with self.assertRaisesRegex(RuntimeError, "regular file buffer"):
                    lumen.workspace.current()
                self.assertFalse(list(target.inbox.iterdir()))
            report = json.loads((first / "report.json").read_text(encoding="utf8"))
            self.assertEqual(report["register"], science.summary(selection.text))
            self.assertEqual(report["original"], ["2, 4, 6, 8", "中文 ABC"])
            self.assertEqual(report["current"], ["literal text", "vim: fake"])
            self.assertTrue(report["scratch"])
            self.assertTrue(report["cleanup"])
            self.assertFalse(target.inbox.exists())
            self.assertEqual((src / "data.tex").read_text(), "unchanged")


if __name__ == "__main__":
    unittest.main(verbosity=2)
