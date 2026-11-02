import { Terminal } from "@xterm/xterm";
import { WebglAddon } from "@xterm/addon-webgl";
import { loadGraphics } from "../src/graphics";
import "@xterm/xterm/css/xterm.css";
const term = new Terminal({
  cols: 80,
  rows: 24,
  allowProposedApi: true,
  allowTransparency: true,
  theme: { background: "#14181b" },
  scrollback: 100,
});
term.open(document.getElementById("terminal")!);
let webgl: WebglAddon | undefined;
function renderer(gpu: boolean) {
  webgl?.dispose();
  webgl = undefined;
  if (gpu)
    term.loadAddon((webgl = new WebglAddon({ preserveDrawingBuffer: true })));
}
if (new URLSearchParams(location.search).has("webgl")) renderer(true);
const graphics = loadGraphics(
  term,
  undefined,
  !new URLSearchParams(location.search).has("noSixel"),
);
let replies: string[] = [];
term.onData((data) => replies.push(data));
const harness = {
  renderer,
  async write(data: string | number[]) {
    await graphics.ready;
    await new Promise<void>((resolve) =>
      term.write(
        typeof data === "string" ? data : new Uint8Array(data),
        resolve,
      ),
    );
    await new Promise(requestAnimationFrame);
    await new Promise(requestAnimationFrame);
  },
  replies() {
    const result = replies;
    replies = [];
    return result;
  },
  cursor() {
    return { x: term.buffer.active.cursorX, y: term.buffer.active.cursorY };
  },
  resize(cols: number, rows: number) {
    term.resize(cols, rows);
  },
  scroll(lines: number) {
    term.scrollLines(lines);
  },
  reset() {
    term.reset();
    graphics.reset();
  },
  pixel(col: number, row: number) {
    const layer =
      document.querySelector<HTMLCanvasElement>(".lumen-kitty-layer")!;
    const x = Math.floor((col * layer.width) / term.cols),
      y = Math.floor((row * layer.height) / term.rows);
    return [...layer.getContext("2d")!.getImageData(x, y, 1, 1).data];
  },
  sixel(x: number, y: number) {
    const image = graphics.images.getImageAtBufferCell(x, y);
    return image
      ? {
          width: image.width,
          height: image.height,
          pixel: [...image.getContext("2d")!.getImageData(0, 0, 1, 1).data],
        }
      : null;
  },
  usage() {
    return graphics.images.storageUsage;
  },
  invisible(x: number, y: number) {
    return !!term.buffer.active.getLine(y)?.getCell(x)?.isInvisible();
  },
  theme(theme: Parameters<typeof Object.assign>[1]) {
    term.options.theme = { ...term.options.theme, ...theme };
  },
  screenPixel(col: number, row: number) {
    const core = (
      term as unknown as {
        _core: {
          _renderService: {
            _renderer: { value: { _gl: WebGL2RenderingContext } };
          };
        };
      }
    )._core;
    const gl = core._renderService._renderer.value._gl;
    const out = new Uint8Array(4);
    gl.readPixels(
      Math.floor((col * gl.drawingBufferWidth) / term.cols),
      gl.drawingBufferHeight -
        1 -
        Math.floor((row * gl.drawingBufferHeight) / term.rows),
      1,
      1,
      gl.RGBA,
      gl.UNSIGNED_BYTE,
      out,
    );
    return [...out];
  },
};
declare global {
  interface Window {
    graphicsHarness: typeof harness;
  }
}
window.graphicsHarness = harness;
