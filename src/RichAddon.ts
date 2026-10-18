import type { IDisposable, ITerminalAddon, Terminal } from "@xterm/xterm";
import katex from "katex";
import {
  decodeRichFrame,
  RICH_OSC,
  RICH_PREFIX,
  type RichFrame,
} from "./rich-protocol";
import "katex/dist/katex.min.css";

/** A viewport-anchored layer owned by the TUI, not a separate preview pane. */
export class RichAddon implements ITerminalAddon {
  private term?: Terminal;
  private layer?: HTMLDivElement;
  private frame: RichFrame | null = null;
  private subscriptions: IDisposable[] = [];
  private animation = 0;
  private suppressed = false;
  private resumeTimer?: ReturnType<typeof setTimeout>;
  private nodes = new Map<string, { key: string; node: HTMLDivElement }>();
  clear() {
    this.frame = null;
    this.nodes.clear();
    this.layer?.replaceChildren();
    clearTimeout(this.resumeTimer);
    this.suppressed = false;
  }
  activate(term: Terminal) {
    this.term = term;
    this.layer = document.createElement("div");
    this.layer.className = "terminal-rich-layer";
    this.layer.setAttribute("aria-label", "终端原位富媒体");
    term.element!.append(this.layer);
    this.subscriptions.push(
      term.parser.registerOscHandler(RICH_OSC, (data) => {
        if (!data.startsWith(RICH_PREFIX)) return false;
        const frame = decodeRichFrame(data);
        if (frame) {
          clearTimeout(this.resumeTimer);
          this.frame = frame;
          this.suppressed = false;
          this.schedule();
        }
        return true;
      }),
      term.onRender(() => this.schedule()),
      term.onResize(() => this.schedule()),
      term.onScroll(() => this.schedule()),
      term.buffer.onBufferChange(() => this.clear()),
      // Conceal stale geometry immediately on input until Neovim supplies a new frame.
      term.onData(() => {
        this.suppressed = true;
        clearTimeout(this.resumeTimer);
        this.schedule();
        // A no-op key (e.g. Esc in Normal mode) may not trigger a Neovim event.
        this.resumeTimer = setTimeout(() => {
          this.suppressed = false;
          this.schedule();
        }, 180);
      }),
    );
  }
  private schedule() {
    if (this.animation) return;
    this.animation = requestAnimationFrame(() => {
      this.animation = 0;
      this.draw();
    });
  }
  private draw() {
    const term = this.term,
      layer = this.layer,
      frame = this.frame;
    if (!term || !layer) return;
    const screen = term.element?.querySelector<HTMLElement>(".xterm-screen");
    if (
      !screen ||
      !frame ||
      this.suppressed ||
      frame.cols !== term.cols ||
      frame.rows !== term.rows ||
      term.buffer.active.viewportY !== term.buffer.active.baseY
    ) {
      layer.hidden = true;
      return;
    }
    layer.hidden = false;
    const rect = screen.getBoundingClientRect(),
      parent = term.element!.getBoundingClientRect();
    Object.assign(layer.style, {
      left: `${rect.left - parent.left}px`,
      top: `${rect.top - parent.top}px`,
      width: `${rect.width}px`,
      height: `${rect.height}px`,
    });
    const cellWidth = rect.width / term.cols,
      cellHeight = rect.height / term.rows;
    const active = new Set<string>();
    for (const item of frame.items) {
      active.add(item.id);
      const key = JSON.stringify([
        item.kind,
        item.source,
        item.data,
        item.mime,
      ]);
      let record = this.nodes.get(item.id);
      if (!record || record.key !== key) {
        record?.node.remove();
        const node = document.createElement("div");
        node.className = `terminal-rich-item rich-${item.kind}`;
        node.dataset.richId = item.id;
        node.dataset.kind = item.kind;
        if (item.kind === "math") {
          const content = document.createElement("div");
          content.className = "terminal-rich-math";
          try {
            katex.render(item.source!, content, {
              displayMode: true,
              throwOnError: true,
              trust: false,
              strict: "ignore",
              maxExpand: 256,
              maxSize: 20,
              output: "htmlAndMathml",
            });
          } catch {
            content.textContent = item.source!;
            content.className += " rich-parse-error";
          }
          node.append(content);
        } else {
          const image = document.createElement("img");
          image.alt = item.alt || "Neovim 本地图片";
          image.draggable = false;
          image.src = `data:${item.mime};base64,${item.data}`;
          image.onload = () => {
            if (image.naturalWidth * image.naturalHeight > 16_777_216) {
              image.remove();
              node.textContent = "图片像素过大";
            }
          };
          image.onerror = () => {
            image.remove();
            node.textContent = "无法解码图片";
          };
          node.append(image);
        }
        layer.append(node);
        record = { key, node };
        this.nodes.set(item.id, record);
      }
      Object.assign(record.node.style, {
        left: `${item.col * cellWidth}px`,
        top: `${item.row * cellHeight}px`,
        width: `${item.width * cellWidth}px`,
        height: `${item.height * cellHeight}px`,
        background: frame.background,
        color: frame.foreground,
        fontSize: `${term.options.fontSize}px`,
      });
      record.node.dataset.row = String(item.row);
      record.node.dataset.height = String(item.height);
      // Keep document/assistive order stable when one item's content is rebuilt.
      layer.append(record.node);
    }
    for (const [id, record] of this.nodes)
      if (!active.has(id)) {
        record.node.remove();
        this.nodes.delete(id);
      }
  }
  dispose() {
    cancelAnimationFrame(this.animation);
    clearTimeout(this.resumeTimer);
    this.subscriptions.forEach((s) => s.dispose());
    this.layer?.remove();
    this.nodes.clear();
    this.term = undefined;
  }
}
