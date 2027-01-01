"""Grid layout for Pi. Source blocks and offsets survive reflow and editor jumps."""
from __future__ import annotations

from dataclasses import dataclass
from functools import lru_cache
import re
import unicodedata
from pathlib import Path
from urllib.parse import unquote

import lumen_tui

CSI = "\033["
RESET = CSI + "0m"
MINT = CSI + "38;2;133;211;185m"
MUTED = CSI + "38;2;142;161;176m"
GOLD = CSI + "38;2;244;192;124m"
WHITE = CSI + "38;2;224;232;237m"
BLUE = CSI + "38;2;143;184;245m"
MAX_DRAFT = 128 * 1024
MAX_ANSWER = 512 * 1024
UNSAFE = re.compile(r"[\x00-\x08\x0b-\x1f\x7f-\x9f\u202a-\u202e\u2066-\u2069\U00100000-\U0010ffff]")


def clean(text):
    # The only VT and vector control cells on screen must originate in our renderer.
    return UNSAFE.sub("\ufffd", str(text).replace("\t", "    "))


def cells(c):
    if unicodedata.combining(c) or c in "\ufe0f\u200d":
        return 0
    return 2 if unicodedata.east_asian_width(c) in "WF" else 1


def cut(text, width):
    text = clean(text).replace("\n", " ")
    for i, c in enumerate(text):
        width -= cells(c)
        if width < 0:
            return text[:i]
    return text


def wrap(text, width):
    rows, start, x = [], 0, 0
    for i, c in enumerate(text):
        w = cells(c)
        if c == "\n" or x + w > width:
            rows.append((start, text[start:i]))
            start, x = (i+1, 0) if c == "\n" else (i, w)
        else:
            x += w
    rows.append((start, text[start:]))
    return rows


def blocks(text):
    """Leave unknown markup and incomplete fences intact, never interpret code as media."""
    lines = text.split("\n")
    i = 0
    while i < len(lines):
        s = lines[i]
        i += 1
        if not s.strip():
            continue
        fence = re.match(r"^\s*(\x60{3,}|~{3,})(.*)", s)
        if fence:
            start = i
            while i < len(lines) and not lines[i].strip().startswith(fence[1]):
                i += 1
            if i < len(lines) and fence[2].strip() in ("math", "tex", "latex"):
                yield "math", "\n".join(lines[start:i])
            else:
                yield "code", "\n".join(lines[start-1:i+1])
            i += 1
            continue
        item = s.strip()
        if item.startswith(("$$", r"\[")):
            end = "$$" if item.startswith("$$") else r"\]"
            while i < len(lines) and not item[2:].endswith(end):
                item += "\n" + lines[i].strip()
                i += 1
            if item[2:].endswith(end):
                yield "math", item[2:-2].strip()
            else:
                yield "plain", item
            continue
        if "|" in s and i < len(lines) and re.fullmatch(r"[\s:|\-]+", lines[i]) and "-" in lines[i] and "|" in lines[i]:
            start = i-1
            while i < len(lines) and "|" in lines[i]:
                i += 1
            yield "table", "\n".join(lines[start:i])
            continue
        image = re.fullmatch(r"!\[[^\]]*\]\((?:<([^>]+)>|([^)]+))\)", item)
        if image:
            yield "image", unquote(image[1] or image[2])
        elif re.match(r"^#{1,6} ", s):
            yield "heading", s.lstrip("# ").strip()
        elif "](" in s or "://" in s or "\x60" in s:
            yield "plain", s
        else:
            yield "paragraph", s


REF = re.compile(r"(.+?)(?::([0-9]{1,8})(?::([0-9]{1,8}))?|#L([0-9]{1,8})(?:C([0-9]{1,8}))?)(?:-L?[0-9]+)?$")


def references(text, root):
    root = Path(root).resolve()
    found = []
    for m in re.finditer(r"\x60([^\n\x60]+)\x60|\]\(<?([^)\n>]+)>?\)|([^\s\x60()\[\]<>]+)", text[:131072]):
        candidate = next(s for s in m.groups() if s)
        match = REF.fullmatch(unquote(candidate.rstrip(",.;，。；")))
        if not match:
            continue
        file, line, column, ln, col = match.groups()
        if "://" in file or file.startswith(("\\", "//")) or re.search(r"[\x00-\x1f:]", file[2:] if re.match(r"^[a-zA-Z]:[/\\]", file) else file):
            continue
        for base in (root, Path.cwd()):
            try:
                path = (base / file).resolve(strict=True)
                if path.is_relative_to(root) and path.is_file():
                    link = (path.relative_to(root).as_posix(), int(line or ln), int(column or col or 1))
                    if link not in found and min(link[1:]) > 0:
                        found.append(link)
                    break
            except (OSError, ValueError, RuntimeError):
                continue
        if len(found) >= 40:
            break
    return found


@dataclass
class Block:
    kind: str
    text: str
    answer: int = 0


@dataclass
class Row:
    block: Block
    offset: int
    text: str
    layout: object = None


def locate(rows, anchor):
    if not anchor:
        return len(rows)
    block, offset = anchor
    best = None
    for index, row in enumerate(rows):
        if row.block is block and row.offset <= offset:
            best = index
    return best if best is not None else 0


@lru_cache(maxsize=512)
def wrapped(text, width):
    return wrap(text, width)


class View:
    def __init__(self, renderer):
        self.renderer = renderer
        self.anchor = None
        self.visible = []
        self.last = []
        self.last_images = None
        self.history = []
        self.count = 0

    def add(self, kind, text, answer=0):
        self.history.append(Block(kind, clean(text), answer))
        self.count += len(text)
        while len(self.history) > 3000 or self.count > 2 * MAX_ANSWER:
            removed = self.history.pop(0)
            self.count -= len(removed.text)
            if self.anchor and self.anchor[0] is removed:
                self.anchor = None

    def layout(self, width, height, stream):
        rows = []
        # Keep the active window smaller than the SDK cache, even on tall screens.
        radius = min(48, max(16, height))
        near = len(self.history) - radius
        if self.anchor:
            near = next((i for i, b in enumerate(self.history) if b is self.anchor[0]), near)
        for i, block in enumerate(self.history):
            kind, text = block.kind, block.text
            layout = None
            if kind in ("heading", "paragraph", "math", "table", "image") and abs(i - near) <= radius:
                layout = self.renderer.get(kind, text, width)
            if layout:
                rows.extend(Row(block, y, "", layout) for y in range(layout.rows))
            else:
                color = {"label": MINT, "user": BLUE, "note": MUTED, "code": GOLD}.get(kind, WHITE)
                rows.extend(Row(block, j, color + line) for j, line in wrapped(text, width))
            if kind in ("user", "table", "math", "image", "code"):
                rows.append(Row(block, len(text)+1, ""))
        if stream:
            # The completed message is committed once via message_end.
            stream = stream[-max(4096, width * height * 2):]
            block = Block("stream", stream)
            rows.extend(Row(block, j, WHITE + line) for j, line in wrap(stream, width))
        self.rows = rows
        self.height = height
        self.top = min(locate(rows, self.anchor), max(0, len(rows) - height))
        self.visible = rows[self.top:self.top + height]

    def scroll(self, delta):
        top = max(0, self.top + delta)
        if top + self.height >= len(self.rows):
            self.anchor = None
        else:
            row = self.rows[top]
            self.anchor = row.block, row.offset

    def draw(self, app, size):
        cols, lines = size
        if cols < 16 or lines < 6:
            self.last = []
            self.last_images = None
            return CSI + "2J" + CSI + "H" + lumen_tui.images(cols, lines, []) + "Pi"
        width = min(cols - 5, 450)
        draft = wrap(app.draft, width)
        at = next(i for i in range(len(draft)-1, -1, -1) if draft[i][0] <= app.pos)
        start = max(0, at - min(5, max(0, lines // 3 - 1)))
        draft = draft[start:start+min(6, lines//3)]
        column = sum(cells(c) for c in draft[at-start][1][:app.pos-draft[at-start][0]])
        h = lines - 3 - len(draft)
        self.layout(width, h, app.stream)
        mode = "Agent" if app.agent else "只读工具"
        state = "生成中 · Esc 停止" if app.busy else "就绪" if app.ready else "连接中"
        header = cut(app.model, max(1, cols-34))
        grid = [MINT + "  π  " + WHITE + header + MUTED +
                cut("   " + mode + "   " + state, cols-6-sum(map(cells, header)))]
        media = []
        if not self.visible and not app.choices and h > 5:
            grid += ["", "  " + MINT + "π  " + WHITE + cut("Pi  /  Lumen", width-3),
                     "  " + MUTED + cut("输入问题，或在 Neovim 中用 Space c o c 追加选区", width),
                     "  " + MUTED + cut("/model 选择模型   /help 查看命令", width)]
        for idx, row in enumerate(self.visible):
            if not row.layout:
                content = row.text
            elif row.layout.ticket:
                content = row.layout.line(row.offset, width)
            else:
                if row.offset == 0 or idx == 0:
                    media.append((row.layout.name, idx+1, 2, width, min(h-idx, row.layout.rows-row.offset),
                                  row.offset, row.layout.rows))
                content = ""
            grid.append("  " + content)
        grid.extend([""] * (1+h-len(grid)))
        if app.choices:
            count = min(h, len(app.choices))
            index = max(0, min(app.index-count//2, len(app.choices)-count))
            grid[1:1+h] = [""] * h
            media = []
            for j in range(count):
                selected = j + index == app.index
                grid[1+j] = (MINT + "  › " if selected else MUTED + "    ") + cut(app.choices[j+index][0], width)
        marker = "  ↑ 历史  " if self.anchor else "  "
        grid.append(MUTED + cut(marker + ("─" * width), cols-1))
        for j, (_, line) in enumerate(draft):
            grid.append((MINT + " › " if start+j == 0 else "   ") + WHITE + line)
        hint = app.notice or "Enter 发送   Alt+O 跳转   PgUp/PgDn 滚动   /help 帮助   Ctrl+D 退出"
        grid.append((GOLD if app.notice else MUTED) + "  " + cut(hint, cols-3))
        # Diff rows: incremental decoding and input don't repaint unchanged math.
        out = [CSI + "?25l"]
        if len(grid) != len(self.last) or size != getattr(self, "size", None):
            self.last = []
            self.size = size
            out.append(CSI + "2J")
        for i, line in enumerate(grid):
            if i >= len(self.last) or self.last[i] != line:
                out.append(f"\033[{i+1};1H" + RESET + CSI + "2K" + line)
        self.last = grid
        if self.last_images != (size, media):
            out.append(lumen_tui.images(cols, lines, media))
            self.last_images = size, media
        if not app.choices:
            out.append(f"\033[{lines-len(draft)+at-start};{4+column}H" + RESET + CSI + "?25h")
        return "".join(out)
