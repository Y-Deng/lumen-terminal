"""Read UTF-8 and VT keys from the current terminal, restoring its state on exit."""
import contextlib
import os
import queue
import re
import sys
import threading
import time

import lumen_tui

CSI = "\x1b["
PASTE = CSI + "200~"
END = CSI + "201~"
KEYS = {
    "\r": "send", "\n": "newline", "\x03": "cancel", "\x04": "quit",
    "\x08": "backspace", "\x7f": "backspace", "\x15": "clear", "\x01": "home", "\x05": "end",
    "\x1bo": "jump", "\x0f": "jump", "\x1b\r": "newline",
    CSI + "Z": "newline", CSI + "13;2u": "newline", CSI + "A": "up", CSI + "B": "down",
    CSI + "C": "right", CSI + "D": "left", CSI + "5~": "pageup", CSI + "6~": "pagedown",
    CSI + "H": "home", CSI + "F": "end", CSI + "1;5H": "home", CSI + "1;5F": "end",
    CSI + "3~": "delete", CSI + "1~": "home", CSI + "4~": "end",
}


class Input:
    def __init__(self):
        self.data = ""
        self.since = 0
        self.paste = False

    def feed(self, chunk):
        self.data += chunk
        while self.data:
            if self.paste:
                at = self.data.find(END)
                if at < 0:
                    # Even an oversized paste must never turn into keystrokes.
                    if len(self.data) > 150000:
                        self.data = self.data[:140000] + self.data[-len(END):]
                    return
                value, self.data = self.data[:at], self.data[at+len(END):]
                self.paste = False
                yield "text", value.replace("\r\n", "\n").replace("\r", "\n")
                continue
            if self.data.startswith(PASTE):
                self.data, self.paste = self.data[len(PASTE):], True
                continue
            plain = re.match(r"[^\x00-\x1f\x7f-\x9f]+", self.data)
            if plain:
                self.data = self.data[plain.end():]
                yield "text", plain[0]
                continue
            key = self.data[0]
            if key == "\x1b":
                match = re.match(r"\x1b(?:\[[0-9;:<?]*[ -/]*[@-~]|O.|[^\[O])", self.data, re.S)
                if not match:
                    if not self.since:
                        self.since = time.monotonic()
                    if time.monotonic() - self.since < 0.065:
                        return
                    self.data, self.since = "", 0
                    yield "escape", ""
                    return
                key = match[0]
            self.data = self.data[len(key):]
            self.since = 0
            if key in KEYS:
                yield KEYS[key], ""
            elif key.startswith(CSI + "<64;"):
                yield "wheelup", ""
            elif key.startswith(CSI + "<65;"):
                yield "wheeldown", ""
            elif key.isprintable():
                yield "text", key


@contextlib.contextmanager
def raw():
    if os.name == "nt":
        import ctypes
        from ctypes import wintypes
        kernel = ctypes.WinDLL("kernel32", use_last_error=True)
        kernel.GetStdHandle.restype = wintypes.HANDLE
        original = []
        try:
            for stream, clear, add in [(-11, 0, 0x5), (-10, 0x57, 0x280)]:
                handle = wintypes.HANDLE(kernel.GetStdHandle(stream))
                mode = wintypes.DWORD()
                if not kernel.GetConsoleMode(handle, ctypes.byref(mode)):
                    raise ctypes.WinError(ctypes.get_last_error())
                original.append((handle, mode.value))
                if not kernel.SetConsoleMode(handle, (mode.value & ~clear) | add):
                    raise ctypes.WinError(ctypes.get_last_error())
            yield
        finally:
            for h, m in original:
                kernel.SetConsoleMode(h, m)
    else:
        import termios
        import tty
        original = termios.tcgetattr(0)
        try:
            tty.setraw(0)
            yield
        finally:
            termios.tcsetattr(0, termios.TCSADRAIN, original)


def output(text):
    sys.stdout.write(text)
    sys.stdout.flush()


@contextlib.contextmanager
def terminal():
    import codecs
    chunks = queue.Queue(64)

    def read():
        decoder = codecs.getincrementaldecoder("utf8")("replace")
        try:
            while data := sys.stdin.buffer.raw.read(16384):
                chunks.put(decoder.decode(data))
        finally:
            chunks.put(None)

    with raw():
        output(CSI + "?1049h" + lumen_tui.presentation(True) + CSI + "?2004h" +
               CSI + "?1000h" + CSI + "?1006h" + CSI + "2J")
        threading.Thread(target=read, daemon=True).start()
        try:
            yield chunks
        finally:
            output(CSI + "?1006l" + CSI + "?1000l" + CSI + "?2004l" +
                   lumen_tui.presentation(False) + CSI + "0m" + CSI + "?25h" + CSI + "?1049l")
