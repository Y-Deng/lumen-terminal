import type {
  Terminal,
  ITerminalAddon,
  IDisposable,
  IMarker,
} from "@xterm/xterm";
import {
  checkSize,
  decodeBase64,
  DIACRITIC_INDEX,
  inflateBounded,
  KITTY_LIMITS,
  kittyErrorAddress,
  number as n,
  parseKitty,
  type KittyCommand,
} from "./kitty-protocol";
import { KittyAnimation } from "./kitty-animation";
import { KittyUnderlay } from "./KittyUnderlay";

interface StoredImage {
  id: number;
  number: number;
  frames: HTMLCanvasElement[];
  readonly current: number;
  animation: KittyAnimation;
}
interface Placement {
  image: StoredImage;
  id: number;
  command: KittyCommand;
  x: number;
  marker?: IMarker;
  anchorOffset?: number;
  parent?: Placement;
  clipTop?: number;
  clipBottom?: number;
}
interface GraphicsBuffer {
  images: Map<number, StoredImage>;
  placements: Set<Placement>;
}
// Private APIs are isolated here and covered by browser/native tests. xterm is pinned.
interface CoreTerminal {
  _core: {
    _bufferService: {
      buffer: {
        x: number;
        y: number;
        ybase: number;
        scrollTop: number;
        scrollBottom: number;
        addMarker(line: number): IMarker;
      };
    };
    _inputHandler: { index(): boolean };
    _renderService: {
      dimensions: { css: { cell: { width: number; height: number } } };
    };
    _themeService: {
      colors: {
        background: Color;
        foreground: Color;
        cursor: Color;
        cursorAccent: Color;
        selectionBackgroundOpaque: Color;
        selectionForeground?: Color;
        ansi: Color[];
      };
      onChangeColors(callback: () => void): IDisposable;
    };
  };
}
interface Color {
  css: string;
  rgba: number;
}
export type KittyFileReader = (
  path: string,
  medium: string,
  offset: number,
  size: number,
) => Promise<Uint8Array<ArrayBuffer>>;
const emptyBuffer = (): GraphicsBuffer => ({
  images: new Map(),
  placements: new Set(),
});
const canvas = (w: number, h: number) => {
  checkSize(w, h);
  const c = document.createElement("canvas");
  c.width = w;
  c.height = h;
  return c;
};

export class KittyAddon implements ITerminalAddon {
  private term!: Terminal;
  private layer!: HTMLCanvasElement;
  private disposables: IDisposable[] = [];
  private normal = emptyBuffer();
  private alternate = emptyBuffer();
  private nextId = 0xffffffff;
  private pending?: { command: KittyCommand; chunks: string[]; length: number };
  private frame = 0;
  private disposed = false;
  private generation = 0;
  private underlay!: KittyUnderlay;
  private indexed = new WeakMap<
    HTMLCanvasElement,
    { bytes: Uint8Array<ArrayBuffer>; channels: number; revision: number }
  >();
  private paletteRevision = 0;
  constructor(private readFile?: KittyFileReader) {}
  private get core() {
    return (this.term as unknown as CoreTerminal)._core;
  }
  private get state() {
    return this.term.buffer.active.type === "alternate"
      ? this.alternate
      : this.normal;
  }
  activate(term: Terminal) {
    this.term = term;
    this.layer = document.createElement("canvas");
    this.layer.className = "lumen-kitty-layer";
    Object.assign(this.layer.style, {
      position: "absolute",
      left: "0",
      top: "0",
      pointerEvents: "none",
      zIndex: "6",
    });
    term.element!.querySelector(".xterm-screen")!.append(this.layer);
    this.underlay = new KittyUnderlay(term, () => this.render());
    this.underlay.sync();
    this.trackScrolling();
    this.disposables.push(
      term.parser.registerApcHandler({ final: "G" }, (data) =>
        this.handle(data),
      ),
      term.onRender(() => this.render()),
      term.onResize(() => this.schedule()),
      term.onScroll(() => this.schedule()),
      term.onWriteParsed(() => this.schedule()),
      this.core._themeService.onChangeColors(() => {
        this.paletteRevision++;
        this.schedule();
      }),
      term.buffer.onBufferChange(() => {
        this.pending = undefined;
        this.clearBuffer(this.alternate);
        this.schedule();
      }),
      term.parser.registerEscHandler({ final: "c" }, () => {
        this.reset();
        return false;
      }),
      term.parser.registerCsiHandler({ final: "J" }, (p) => {
        if (p[0] === 2) this.delete({ a: "d" });
        return false;
      }),
    );
  }
  private trackScrolling() {
    // xterm markers track line insertion/deletion but not shiftElements, and
    // cannot express the Kitty rule that images crossing a margin stay fixed.
    const wrap = (
      object: object,
      name: string,
      region: (
        args: unknown[],
      ) => { top: number; bottom: number; delta: number } | undefined,
    ) => {
      const target = object as Record<string, (...args: unknown[]) => unknown>,
        original = target[name];
      const wrapped = (...args: unknown[]) => {
        const r = region(args),
          b = this.core._bufferService.buffer;
        const snapshots = r
          ? [...this.state.placements]
              .filter((p) => p.marker && !p.marker.isDisposed)
              .map((p) => ({
                p,
                y: p.marker!.line - (p.anchorOffset ?? 0) - b.ybase,
              }))
          : [];
        const result = original.apply(object, args);
        if (r)
          for (const { p, y } of snapshots) {
            const rows = this.size(p).rows,
              start = y + (p.clipTop ?? 0),
              end = y + rows - (p.clipBottom ?? 0);
            let next = y;
            if (start >= r.top && end <= r.bottom + 1) {
              next += r.delta;
              p.clipTop = Math.max(p.clipTop ?? 0, r.top - next);
              p.clipBottom = Math.max(
                p.clipBottom ?? 0,
                next + rows - r.bottom - 1,
              );
              if (p.clipTop + p.clipBottom >= rows) {
                this.removePlacement(this.state, p);
                continue;
              }
            }
            p.marker?.dispose();
            p.anchorOffset = Math.max(0, rows - 1 - (p.clipBottom ?? 0));
            p.marker = b.addMarker(b.ybase + next + p.anchorOffset);
          }
        return result;
      };
      target[name] = wrapped;
      this.disposables.push({
        dispose: () => {
          if (target[name] === wrapped) target[name] = original;
        },
      });
    };
    wrap(this.core._bufferService, "scroll", () => {
      const b = this.core._bufferService.buffer;
      return this.term.buffer.active.type === "normal" &&
        b.scrollTop === 0 &&
        b.scrollBottom === this.term.rows - 1
        ? undefined
        : { top: b.scrollTop, bottom: b.scrollBottom, delta: -1 };
    });
    for (const name of [
      "scrollUp",
      "scrollDown",
      "insertLines",
      "deleteLines",
      "reverseIndex",
    ]) {
      wrap(this.core._inputHandler, name, (args) => {
        const b = this.core._bufferService.buffer;
        if (name === "reverseIndex" && b.y !== b.scrollTop) return;
        const line = name === "insertLines" || name === "deleteLines";
        if (line && (b.y < b.scrollTop || b.y > b.scrollBottom)) return;
        const top = line ? b.y : b.scrollTop;
        const count =
          name === "reverseIndex"
            ? 1
            : (args[0] as { params: number[] }).params[0] || 1;
        return {
          top,
          bottom: b.scrollBottom,
          delta:
            Math.min(count, b.scrollBottom - top + 1) *
            (name === "scrollUp" || name === "deleteLines" ? -1 : 1),
        };
      });
    }
  }
  private schedule() {
    if (!this.frame && !this.disposed)
      this.frame = requestAnimationFrame(() => {
        this.frame = 0;
        const wasActive = this.underlay.active;
        this.render();
        if (wasActive || this.underlay.active)
          this.term.refresh(0, this.term.rows - 1);
      });
  }
  private respond(c: KittyCommand, message: string, id = n(c, "i")) {
    if (this.disposed || (message === "OK" ? n(c, "q") >= 1 : n(c, "q") >= 2))
      return;
    if (!id && !n(c, "I") && c.a !== "q") return;
    this.term.input(
      `\x1b_Gi=${id}${n(c, "I") ? `,I=${n(c, "I")}` : ""}${n(c, "p") ? `,p=${n(c, "p")}` : ""};${message}\x1b\\`,
      false,
    );
  }
  private find(c: KittyCommand) {
    const image = n(c, "I")
      ? [...this.state.images.values()]
          .reverse()
          .find((im) => im.number === n(c, "I"))
      : this.state.images.get(n(c, "i"));
    if (!image) throw new Error("ENOENT:image not found");
    return image;
  }
  private async handle(data: string): Promise<boolean> {
    let c: KittyCommand = kittyErrorAddress(data);
    const generation = this.generation;
    try {
      const parsed = parseKitty(data);
      c = parsed.command;
      if (c.a === "d") {
        this.pending = undefined;
        this.delete(c);
        this.schedule();
        return true;
      }
      if (
        this.pending &&
        Object.keys(c).some(
          (key) => !"mq".includes(key) && !(key === "a" && c.a === "f"),
        )
      ) {
        this.pending = undefined;
        throw new Error("EINVAL:interrupted chunked transmission");
      }
      if (n(c, "m") > 1) throw new Error("EINVAL:invalid m value");
      let payload = parsed.payload;
      if (this.pending || n(c, "m")) {
        const p = this.pending ?? { command: c, chunks: [], length: 0 };
        p.length += payload.length;
        if (
          p.chunks.length >= 16384 ||
          p.length > Math.ceil(KITTY_LIMITS.bytes / 3) * 4
        ) {
          this.pending = undefined;
          c = p.command;
          throw new Error("E2BIG:chunked image exceeds limit");
        }
        p.chunks.push(payload);
        this.pending = p;
        if (n(c, "m")) return true;
        payload = p.chunks.join("");
        c = p.command;
        this.pending = undefined;
      }
      const action = c.a ?? "t";
      if (action === "p") {
        const image = this.find(c);
        this.place(image, c);
        this.respond(c, "OK", image.id);
      } else if (action === "a") {
        this.animate(this.find(c), c);
        this.respond(c, "OK", this.find(c).id);
      } else if (action === "c") {
        this.compose(this.find(c), c);
        this.respond(c, "OK", this.find(c).id);
      } else if (["t", "T", "q", "f"].includes(action)) {
        let bytes = decodeBase64(payload);
        if ((c.t ?? "d") !== "d") {
          if (!["f", "t", "s"].includes(c.t) || !this.readFile)
            throw new Error("ENOTSUP:transmission medium not supported");
          const size =
            n(c, "S") ||
            (c.t === "s" && !c.o && [8, 16, 24, 32].includes(n(c, "f", 32))
              ? (n(c, "s") * n(c, "v") * n(c, "f", 32)) / 8
              : 0);
          try {
            bytes = await this.readFile(
              new TextDecoder("utf-8", { fatal: true }).decode(bytes),
              c.t,
              n(c, "O"),
              size,
            );
          } catch {
            throw new Error("EBADF:Failed to read image file");
          }
        }
        if (c.o) {
          if (c.o !== "z") throw new Error("ENOTSUP:compression not supported");
          bytes = await inflateBounded(bytes);
        }
        const decoded = await this.decode(c, bytes);
        if (this.disposed || this.generation !== generation) return true;
        if (action === "q") this.respond(c, "OK");
        else if (action === "f") {
          const image = this.find(c);
          this.addFrame(image, decoded, c);
          this.respond(c, "OK", image.id);
        } else {
          const id = n(c, "i") || this.allocateId();
          const animation = new KittyAnimation(() => this.schedule());
          const image: StoredImage = {
            id,
            number: n(c, "I"),
            frames: [decoded],
            animation,
            get current() {
              return animation.visible;
            },
          };
          this.evict(
            decoded.width * decoded.height * 4 +
              (this.indexed.get(decoded)?.bytes.length ?? 0),
          );
          this.removeImage(this.state, id);
          this.state.images.set(id, image);
          if (action === "T") this.place(image, c);
          this.respond(c, "OK", n(c, "i") || n(c, "I") ? id : 0);
        }
      } else throw new Error("ENOTSUP:unsupported graphics action");
    } catch (error) {
      this.pending = undefined;
      // Never leak a path, browser exception or OS error back to an untrusted process.
      const message =
        error instanceof Error &&
        /^(EINVAL|ENOENT|ENOTSUP|E2BIG|ENOSPC|ENOPARENT|ECYCLE|ETOODEEP|EBADF):[\x20-\x7e]+$/.test(
          error.message,
        )
          ? error.message
          : "EINVAL:invalid image data";
      this.respond(c, message);
    }
    this.schedule();
    return true;
  }
  private allocateId() {
    while (this.state.images.has(this.nextId))
      this.nextId = this.nextId > 1 ? this.nextId - 1 : 0xffffffff;
    return this.nextId--;
  }
  private async decode(c: KittyCommand, bytes: Uint8Array<ArrayBuffer>) {
    const format = n(c, "f", 32);
    let w = n(c, "s"),
      h = n(c, "v");
    if (format === 100) {
      if (
        bytes.length < 24 ||
        ![137, 80, 78, 71, 13, 10, 26, 10].every((b, i) => bytes[i] === b)
      )
        throw new Error("EINVAL:invalid PNG");
      const view = new DataView(
        bytes.buffer,
        bytes.byteOffset,
        bytes.byteLength,
      );
      w = view.getUint32(16);
      h = view.getUint32(20);
      checkSize(w, h);
      const bitmap = await createImageBitmap(
        new Blob([bytes], { type: "image/png" }),
      );
      try {
        const result = canvas(w, h);
        result.getContext("2d")!.drawImage(bitmap, 0, 0);
        return result;
      } finally {
        bitmap.close();
      }
    }
    if (![8, 16, 24, 32].includes(format))
      throw new Error("ENOTSUP:pixel format not supported");
    checkSize(w, h);
    const channels = format / 8;
    if (bytes.length !== w * h * channels)
      throw new Error("EINVAL:pixel data size mismatch");
    if (format === 8 || format === 16) {
      const result = canvas(w, h);
      this.indexed.set(result, { bytes, channels, revision: -1 });
      this.refreshIndexed(result);
      return result;
    }
    const rgba = new Uint8ClampedArray(w * h * 4);
    for (let src = 0, dst = 0; src < bytes.length; src += channels, dst += 4) {
      rgba[dst] = bytes[src];
      rgba[dst + 1] = bytes[src + 1];
      rgba[dst + 2] = bytes[src + 2];
      rgba[dst + 3] = channels === 4 ? bytes[src + 3] : 255;
    }
    const result = canvas(w, h);
    result.getContext("2d")!.putImageData(new ImageData(rgba, w, h), 0, 0);
    return result;
  }
  private refreshIndexed(image: HTMLCanvasElement) {
    const data = this.indexed.get(image);
    if (!data || data.revision === this.paletteRevision) return;
    const colors = this.core._themeService.colors,
      theme = this.term.options.theme ?? {};
    const palette = colors.ansi.slice(0, 248).map((c) => c.rgba);
    palette.push(
      colors.background.rgba,
      colors.foreground.rgba,
      theme.selectionBackground
        ? colors.selectionBackgroundOpaque.rgba
        : colors.foreground.rgba,
      colors.selectionForeground?.rgba ?? colors.background.rgba,
      colors.cursor.rgba,
      colors.cursorAccent.rgba,
      colors.foreground.rgba,
      colors.foreground.rgba,
    );
    const rgba = new Uint8ClampedArray(image.width * image.height * 4);
    for (
      let src = 0, dst = 0;
      src < data.bytes.length;
      src += data.channels, dst += 4
    ) {
      const color = palette[data.bytes[src]];
      rgba[dst] = color >>> 24;
      rgba[dst + 1] = (color >>> 16) & 255;
      rgba[dst + 2] = (color >>> 8) & 255;
      rgba[dst + 3] = data.channels === 2 ? data.bytes[src + 1] : 255;
    }
    image
      .getContext("2d")!
      .putImageData(new ImageData(rgba, image.width, image.height), 0, 0);
    data.revision = this.paletteRevision;
  }
  private size(p: Placement) {
    const c = p.command,
      im = p.image.frames[p.image.current],
      cell = this.core._renderService.dimensions.css.cell;
    const sx = Math.min(n(c, "x"), im.width),
      sy = Math.min(n(c, "y"), im.height);
    const sw = Math.min(n(c, "w") || im.width, im.width - sx),
      sh = Math.min(n(c, "h") || im.height, im.height - sy);
    const ox = Math.min(n(c, "X"), cell.width - 1),
      oy = Math.min(n(c, "Y"), cell.height - 1);
    let width = n(c, "c") ? n(c, "c") * cell.width - ox : 0,
      height = n(c, "r") ? n(c, "r") * cell.height - oy : 0;
    if (!width && !height) {
      width = sw;
      height = sh;
    } else if (!width) width = (height * sw) / (sh || 1);
    else if (!height) height = (width * sh) / (sw || 1);
    const scale = Math.min(width / (sw || 1), height / (sh || 1));
    return {
      sx,
      sy,
      sw,
      sh,
      ox,
      oy,
      width,
      height,
      dw: sw * scale,
      dh: sh * scale,
      cols: Math.ceil((width + ox) / cell.width),
      rows: Math.ceil((height + oy) / cell.height),
    };
  }
  private place(image: StoredImage, c: KittyCommand) {
    if (n(c, "c") > 10000 || n(c, "r") > 10000)
      throw new Error("E2BIG:placement too large");
    const old = n(c, "p")
      ? [...this.state.placements].find(
          (p) => p.image === image && p.id === n(c, "p"),
        )
      : undefined;
    let parent: Placement | undefined;
    if (n(c, "P")) {
      if (n(c, "U"))
        throw new Error("EINVAL:virtual placement cannot be relative");
      parent = [...this.state.placements].find(
        (p) => p.image.id === n(c, "P") && p.id === n(c, "Q"),
      );
      if (!parent) throw new Error("ENOPARENT:parent placement not found");
      let depth = 0;
      for (
        let ancestor: Placement | undefined = parent;
        ancestor;
        ancestor = ancestor.parent
      ) {
        if (ancestor === old)
          throw new Error("ECYCLE:relative placement cycle");
        if (++depth > 32)
          throw new Error("ETOODEEP:relative placement chain too deep");
      }
      // Replacing an existing parent moves its entire subtree, not just this
      // node. Validate the resulting depth before changing any live links.
      if (old) {
        const descendants = (node: Placement): number => {
          let height = 0;
          for (const child of this.state.placements)
            if (child.parent === node)
              height = Math.max(height, 1 + descendants(child));
          return height;
        };
        if (depth + descendants(old) > 32)
          throw new Error("ETOODEEP:relative placement chain too deep");
      }
    }
    if (!old && this.state.placements.size >= KITTY_LIMITS.placements)
      throw new Error("ENOSPC:too many placements");
    const b = this.core._bufferService.buffer;
    const p: Placement = {
      image,
      id: n(c, "p"),
      command: { ...c },
      x: b.x,
      parent,
    };
    if (!n(c, "U") && !parent) {
      p.anchorOffset = Math.max(
        0,
        Math.min(this.size(p).rows - 1, this.term.rows - 1 - b.y),
      );
      p.marker = b.addMarker(b.ybase + b.y + p.anchorOffset);
    }
    if (old) {
      old.marker?.dispose();
      for (const child of this.state.placements)
        if (child.parent === old) child.parent = p;
      this.state.placements.delete(old);
    }
    this.state.placements.add(p);
    if (!n(c, "U") && !parent && n(c, "C") !== 1) {
      const size = this.size(p);
      for (let row = 0; row < Math.min(size.rows, this.term.rows); row++)
        this.core._inputHandler.index();
      b.x = Math.min(this.term.cols - 1, b.x + size.cols);
    }
  }
  private removePlacement(state: GraphicsBuffer, p: Placement) {
    for (const child of [...state.placements])
      if (child.parent === p) {
        this.removePlacement(state, child);
        if (
          ![...state.placements].some(
            (placement) => placement.image === child.image,
          )
        )
          this.removeImage(state, child.image.id);
      }
    p.marker?.dispose();
    state.placements.delete(p);
  }
  private removeImage(state: GraphicsBuffer, id: number) {
    const image = state.images.get(id);
    if (!image) return;
    image.animation.dispose();
    for (const p of [...state.placements])
      if (p.image === image) this.removePlacement(state, p);
    state.images.delete(id);
  }
  private delete(c: KittyCommand) {
    const selector = c.d ?? "a",
      lower = selector.toLowerCase(),
      state = this.state;
    const target = ["i", "n"].includes(lower)
      ? (() => {
          try {
            return this.find(c);
          } catch {
            return undefined;
          }
        })()
      : undefined;
    const matched = new Set<StoredImage>();
    if (["i", "n"].includes(lower) && target) matched.add(target);
    if (lower === "r")
      for (const im of state.images.values())
        if (im.id >= n(c, "x") && im.id <= n(c, "y")) matched.add(im);
    if (lower === "f") {
      if (!target) {
        try {
          const im = this.find(c);
          const frame = n(c, "r", 1) - 1;
          if (frame >= 0 && frame < im.frames.length && im.frames.length > 1) {
            im.frames.splice(frame, 1);
            im.animation.deleted(frame);
          } else if (frame === 0 && im.frames.length === 1 && selector === "F")
            this.removeImage(state, im.id);
        } catch {}
      }
      return;
    }
    const virtual = this.placeholders();
    for (const p of [...state.placements]) {
      const pos = this.position(p, virtual),
        box = this.size(p),
        x = lower === "c" ? this.term.buffer.active.cursorX : n(c, "x") - 1,
        y = lower === "c" ? this.term.buffer.active.cursorY : n(c, "y") - 1;
      const hitsX = pos && x >= pos.x && x < pos.x + box.cols,
        hitsY =
          pos &&
          y >= pos.y + (p.clipTop ?? 0) &&
          y < pos.y + box.rows - (p.clipBottom ?? 0);
      const visible =
        pos &&
        pos.x + box.cols > 0 &&
        pos.x < this.term.cols &&
        pos.y + box.rows - (p.clipBottom ?? 0) > 0 &&
        pos.y + (p.clipTop ?? 0) < this.term.rows;
      const hit = ["i", "n"].includes(lower)
        ? p.image === target && (!n(c, "p") || p.id === n(c, "p"))
        : lower === "r"
          ? matched.has(p.image)
          : n(p.command, "U")
            ? false
            : lower === "a"
              ? visible
              : lower === "z"
                ? n(p.command, "z") === n(c, "z")
                : lower === "x"
                  ? hitsX
                  : lower === "y"
                    ? hitsY
                    : ["p", "c", "q"].includes(lower)
                      ? hitsX &&
                        hitsY &&
                        (lower !== "q" || n(p.command, "z") === n(c, "z"))
                      : false;
      if (hit) {
        matched.add(p.image);
        this.removePlacement(state, p);
      }
    }
    if (selector !== lower)
      for (const im of matched)
        if (![...state.placements].some((p) => p.image === im))
          this.removeImage(state, im.id);
  }
  private position(
    p: Placement,
    virtual = new Map<Placement, { x: number; y: number }>(),
  ): { x: number; y: number } | undefined {
    if (n(p.command, "U")) return virtual.get(p);
    if (p.parent) {
      const pos = this.position(p.parent, virtual);
      return (
        pos && { x: pos.x + n(p.command, "H"), y: pos.y + n(p.command, "V") }
      );
    }
    if (p.marker?.isDisposed) return undefined;
    return p.marker
      ? {
          x: p.x,
          y:
            p.marker.line -
            (p.anchorOffset ?? 0) -
            this.term.buffer.active.viewportY,
        }
      : undefined;
  }
  /** Real placeholder origins may be in scrollback while their children are
   * still visible. Derive them from buffer text, also for coordinate deletion. */
  private placeholders(
    visit?: (
      p: Placement,
      x: number,
      y: number,
      col: number,
      row: number,
      cell: import("@xterm/xterm").IBufferCell,
      line: import("@xterm/xterm").IBufferLine,
    ) => void,
  ) {
    const virtual = new Map<Placement, { x: number; y: number }>();
    const prototypes = [...this.state.placements].filter((p) =>
      n(p.command, "U"),
    );
    if (!prototypes.length) return virtual;
    const buffer = this.term.buffer.active;
    const history = [...this.state.placements].some(
      (p) => p.parent && n(p.parent.command, "U"),
    );
    const start = history ? 0 : buffer.viewportY;
    const end = history
      ? buffer.length
      : Math.min(buffer.length, buffer.viewportY + this.term.rows);
    for (let index = start; index < end; index++) {
      const line = buffer.getLine(index);
      if (!line || !line.translateToString().includes("\u{10eeee}")) continue;
      const y = index - buffer.viewportY;
      let previous:
        | {
            fg: number;
            mode: number;
            underline: number;
            row: number;
            col: number;
            high: number;
          }
        | undefined;
      for (let x = 0; x < line.length; x++) {
        const cell = line.getCell(x),
          chars = cell?.getChars();
        if (!cell || !chars?.startsWith("\u{10eeee}")) {
          previous = undefined;
          continue;
        }
        // A default foreground is not an image ID; distinguish palette and RGB
        // color modes when deciding whether omitted diacritics can inherit.
        if (cell.isFgDefault()) {
          previous = undefined;
          continue;
        }
        const fg = cell.getFgColor(),
          mode = cell.getFgColorMode();
        const underline =
          ((cell as unknown as { extended?: { underlineColor: number } })
            .extended?.underlineColor ?? 0) & 0xffffff;
        const marks = [...chars.slice(2)]
          .map((mark) => DIACRITIC_INDEX.get(mark))
          .filter((v) => v !== undefined);
        const inherits =
          previous &&
          previous.fg === fg &&
          previous.mode === mode &&
          previous.underline === underline;
        const row = marks[0] ?? (inherits ? previous!.row : 0);
        const col =
          marks[1] ??
          (inherits && row === previous!.row ? previous!.col + 1 : 0);
        const high =
          marks[2] ??
          (inherits && row === previous!.row && col === previous!.col + 1
            ? previous!.high
            : 0);
        previous = { fg, mode, underline, row, col, high };
        const id = (fg & 0xffffff) + high * 0x1000000;
        const p = prototypes.find(
          (p) => p.image.id === id && (!underline || p.id === underline),
        );
        if (!p) continue;
        const origin = { x: x - col, y: y - row },
          old = virtual.get(p);
        virtual.set(
          p,
          old
            ? { x: Math.min(old.x, origin.x), y: Math.min(old.y, origin.y) }
            : origin,
        );
        if (y >= 0 && y < this.term.rows && x < this.term.cols)
          visit?.(p, x, y, col, row, cell, line);
      }
    }
    return virtual;
  }
  private render() {
    if (this.disposed) return;
    const { width: cw, height: ch } =
      this.core._renderService.dimensions.css.cell;
    if (!cw || !ch) return;
    const width = Math.ceil(cw * this.term.cols),
      height = Math.ceil(ch * this.term.rows),
      dpr = window.devicePixelRatio || 1;
    const wasUnderlayActive = this.underlay.active;
    this.underlay.active = [...this.state.placements].some(
      (p) => n(p.command, "z") < 0,
    );
    if (
      (this.underlay.sync() && this.underlay.active) ||
      (wasUnderlayActive && !this.underlay.active)
    )
      this.term.refresh(0, this.term.rows - 1);
    for (const layer of [this.layer, this.underlay.canvas])
      if (
        layer.width !== Math.ceil(width * dpr) ||
        layer.height !== Math.ceil(height * dpr)
      ) {
        layer.width = Math.ceil(width * dpr);
        layer.height = Math.ceil(height * dpr);
        layer.style.width = `${width}px`;
        layer.style.height = `${height}px`;
      }
    const ctx = this.layer.getContext("2d")!;
    const under = this.underlay.canvas.getContext("2d")!;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, width, height);
    under.setTransform(dpr, 0, 0, dpr, 0, 0);
    under.clearRect(0, 0, width, height);
    if (this.underlay.dom && this.underlay.active) {
      under.fillStyle = this.core._themeService.colors.background.css;
      under.fillRect(0, 0, width, height);
    }
    const tileDraws: {
      p: Placement;
      x: number;
      y: number;
      col: number;
      row: number;
    }[] = [];
    let tiles = 0;
    let redrawStart = this.term.rows,
      redrawEnd = -1;
    const virtual = this.placeholders((p, x, y, col, row, cell, line) => {
      // A fallback font may draw the private-use glyph wider than one cell.
      // Conceal only this buffer cell (not the input SGR state), preserving
      // its color ID and combining text. New text overwrites this attribute.
      // FgFlags.INVISIBLE is part of the pinned xterm buffer adapter.
      if (!cell.isInvisible()) {
        (cell as unknown as { fg: number }).fg |= 0x40000000;
        (
          line as unknown as { setCell(index: number, cell: unknown): void }
        ).setCell(x, cell);
        redrawStart = Math.min(redrawStart, y);
        redrawEnd = Math.max(redrawEnd, y);
      }
      const box = this.size(p);
      if (row < box.rows && col < box.cols)
        tileDraws.push({ p, x, y, col, row });
      tiles++;
    });
    let visible = 0;
    let backgroundsApplied = false;
    const applyBackgrounds = () => {
      if (backgroundsApplied) return;
      backgroundsApplied = true;
      for (let y = 0; y < this.term.rows; y++) {
        const line = this.term.buffer.active.getLine(
          this.term.buffer.active.viewportY + y,
        );
        for (let x = 0; x < this.term.cols; x++) {
          const cell = line?.getCell(x);
          if (!cell) continue;
          const inverse = !!cell.isInverse();
          const rgb = inverse ? cell.isFgRGB() : cell.isBgRGB(),
            pal = inverse ? cell.isFgPalette() : cell.isBgPalette();
          if (!rgb && !pal && !inverse) continue;
          const color = inverse ? cell.getFgColor() : cell.getBgColor();
          if (this.underlay.dom) {
            under.fillStyle = rgb
              ? `#${color.toString(16).padStart(6, "0")}`
              : pal
                ? this.core._themeService.colors.ansi[color].css
                : this.core._themeService.colors.foreground.css;
            under.fillRect(x * cw, y * ch, cw, ch);
          } else under.clearRect(x * cw, y * ch, cw, ch);
        }
      }
    };
    for (const p of [...this.state.placements].sort(
      (a, b) =>
        n(a.command, "z") - n(b.command, "z") || a.image.id - b.image.id,
    )) {
      if (!this.state.placements.has(p)) continue;
      const z = n(p.command, "z");
      if (z >= -1073741824 && this.underlay.active) applyBackgrounds();
      const target = z < 0 ? under : ctx;
      if (n(p.command, "U")) {
        for (const tile of tileDraws.filter((t) => t.p === p)) {
          target.save();
          target.beginPath();
          target.rect(tile.x * cw, tile.y * ch, cw, ch);
          target.clip();
          this.draw(
            target,
            p,
            (tile.x - tile.col) * cw,
            (tile.y - tile.row) * ch,
          );
          target.restore();
        }
        continue;
      }
      if (p.marker?.isDisposed) {
        this.removePlacement(this.state, p);
        continue;
      }
      const pos = this.position(p, virtual);
      if (pos && pos.y < this.term.rows && pos.y + this.size(p).rows > 0) {
        this.draw(target, p, pos.x * cw, pos.y * ch);
        visible++;
      }
    }
    if (this.underlay.active) applyBackgrounds();
    this.layer.dataset.placements = String(visible);
    this.layer.dataset.tiles = String(tiles);
    this.layer.style.visibility = visible || tiles ? "visible" : "hidden";
    if (redrawEnd >= 0) this.term.refresh(redrawStart, redrawEnd);
  }
  private draw(
    ctx: CanvasRenderingContext2D,
    p: Placement,
    x: number,
    y: number,
  ) {
    const b = this.size(p);
    this.refreshIndexed(p.image.frames[p.image.current]);
    ctx.save();
    if (p.clipTop || p.clipBottom) {
      const ch = this.core._renderService.dimensions.css.cell.height;
      ctx.beginPath();
      ctx.rect(
        x,
        y + (p.clipTop ?? 0) * ch,
        b.width + b.ox,
        Math.max(0, b.rows - (p.clipTop ?? 0) - (p.clipBottom ?? 0)) * ch,
      );
      ctx.clip();
    }
    // Browser bilinear sampling can bleed pixels outside a cropped source rect.
    ctx.imageSmoothingEnabled =
      !n(p.command, "x") &&
      !n(p.command, "y") &&
      !n(p.command, "w") &&
      !n(p.command, "h") &&
      !this.indexed.has(p.image.frames[p.image.current]);
    if (b.sw && b.sh && b.dw && b.dh)
      ctx.drawImage(
        p.image.frames[p.image.current],
        b.sx,
        b.sy,
        b.sw,
        b.sh,
        x + b.ox,
        y + b.oy,
        b.dw,
        b.dh,
      );
    ctx.restore();
  }
  private usage() {
    return [
      ...this.normal.images.values(),
      ...this.alternate.images.values(),
    ].reduce(
      (sum, im) =>
        sum +
        im.frames.reduce(
          (s, f) =>
            s +
            f.width * f.height * 4 +
            (this.indexed.get(f)?.bytes.length ?? 0),
          0,
        ),
      0,
    );
  }
  private evict(extra: number) {
    for (const state of [this.normal, this.alternate])
      for (const im of [...state.images.values()].sort(
        (a, b) =>
          Number([...state.placements].some((p) => p.image === a)) -
          Number([...state.placements].some((p) => p.image === b)),
      )) {
        if (
          this.usage() + extra <= KITTY_LIMITS.storage &&
          state.images.size < KITTY_LIMITS.images
        )
          break;
        this.removeImage(state, im.id);
      }
    if (this.usage() + extra > KITTY_LIMITS.storage)
      throw new Error("ENOSPC:graphics storage exhausted");
  }
  private addFrame(
    im: StoredImage,
    decoded: HTMLCanvasElement,
    c: KittyCommand,
  ) {
    this.requireAnimation(im);
    if (this.indexed.has(decoded))
      throw new Error("ENOTSUP:indexed images cannot be animation frames");
    const base = im.frames[0],
      index = n(c, "r") ? n(c, "r") - 1 : im.frames.length;
    if (n(c, "r") && index >= im.frames.length)
      throw new Error("ENOENT:animation frame not found");
    if (
      n(c, "X") > 1 ||
      n(c, "x") + decoded.width > base.width ||
      n(c, "y") + decoded.height > base.height
    )
      throw new Error("EINVAL:invalid frame rectangle or composition mode");
    if (index === im.frames.length && im.frames.length >= 256)
      throw new Error("ENOSPC:too many animation frames");
    if (
      index === im.frames.length &&
      this.usage() + base.width * base.height * 4 > KITTY_LIMITS.storage
    )
      throw new Error("ENOSPC:animation storage exhausted");
    const target = canvas(base.width, base.height),
      ctx = target.getContext("2d")!;
    const background = n(c, "r")
      ? im.frames[index]
      : n(c, "c")
        ? im.frames[n(c, "c") - 1]
        : undefined;
    if (!n(c, "r") && n(c, "c") && !background)
      throw new Error("ENOENT:animation base frame not found");
    if (background) ctx.drawImage(background, 0, 0);
    else {
      const color = n(c, "Y");
      ctx.fillStyle = `rgba(${color >>> 24},${(color >>> 16) & 255},${(color >>> 8) & 255},${(color & 255) / 255})`;
      ctx.fillRect(0, 0, base.width, base.height);
    }
    if (n(c, "X") === 1)
      ctx.clearRect(n(c, "x"), n(c, "y"), decoded.width, decoded.height);
    ctx.drawImage(decoded, n(c, "x"), n(c, "y"));
    const added = index === im.frames.length;
    im.frames[index] = target;
    im.animation.updated(index, n(c, "z"), added);
  }
  private requireAnimation(im: StoredImage) {
    if (this.indexed.has(im.frames[0]))
      throw new Error("ENOTSUP:indexed images do not support animation");
  }
  private animate(im: StoredImage, c: KittyCommand) {
    this.requireAnimation(im);
    im.animation.control(c);
  }
  private compose(im: StoredImage, c: KittyCommand) {
    this.requireAnimation(im);
    const src = im.frames[n(c, "r") - 1],
      dst = im.frames[n(c, "c") - 1];
    if (!src || !dst) throw new Error("ENOENT:animation frame not found");
    const x = n(c, "x"),
      y = n(c, "y"),
      sx = n(c, "X"),
      sy = n(c, "Y"),
      w = n(c, "w") || src.width,
      h = n(c, "h") || src.height;
    if (
      n(c, "C") > 1 ||
      x + w > dst.width ||
      y + h > dst.height ||
      sx + w > src.width ||
      sy + h > src.height ||
      (src === dst && x < sx + w && sx < x + w && y < sy + h && sy < y + h)
    )
      throw new Error("EINVAL:invalid composition rectangle");
    const ctx = dst.getContext("2d")!;
    if (n(c, "C") === 1) ctx.clearRect(x, y, w, h);
    ctx.drawImage(src, sx, sy, w, h, x, y, w, h);
  }
  private clearBuffer(state: GraphicsBuffer) {
    for (const id of [...state.images.keys()]) this.removeImage(state, id);
  }
  reset() {
    this.generation++;
    this.pending = undefined;
    this.clearBuffer(this.normal);
    this.clearBuffer(this.alternate);
    this.schedule();
  }
  dispose() {
    this.disposed = true;
    this.reset();
    cancelAnimationFrame(this.frame);
    for (const d of this.disposables) d.dispose();
    this.layer?.remove();
    this.underlay?.dispose();
  }
}
