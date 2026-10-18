import { ImageAddon } from "@xterm/addon-image";
import { Unicode11Addon } from "@xterm/addon-unicode11";
import { KittyAddon, type KittyFileReader } from "./KittyAddon";
import type { Terminal } from "@xterm/xterm";

export function loadGraphics(
  term: Terminal,
  readFile?: KittyFileReader,
  sixelSupport = true,
) {
  // The default Unicode 6 table treats U+0487 (placeholder column 34) as
  // spacing, causing shifted images and stale cells in real Yazi previews.
  term.loadAddon(new Unicode11Addon());
  term.unicode.activeVersion = "11";
  const images = new ImageAddon({
    kittySupport: false, // Lumen implements placement/cache/placeholder semantics separately.
    sixelSupport,
    sixelPaletteLimit: 4096,
    pixelLimit: 16_777_216,
    storageLimit: 128,
    sixelSizeLimit: 33_554_432,
    iipSizeLimit: 33_554_432,
  });
  term.loadAddon(images);
  // ImageAddon constructs its WASM SIXEL decoder asynchronously. Starting the
  // PTY before this resolves silently loses the first DCS on a cold launch.
  // This narrow adapter is for the pinned ImageAddon version, not a sleep in
  // the byte pipeline. No shell starts if decoder initialization fails.
  let cancelled = false;
  term.loadAddon({
    activate() {},
    dispose() {
      cancelled = true;
    },
  });
  const ready = (async () => {
    if (!sixelSupport) return;
    const handlers = (
      images as unknown as {
        _handlers: Map<string, { _dec?: unknown }>;
      }
    )._handlers;
    const deadline = performance.now() + 10000;
    while (!cancelled && !handlers.get("sixel")?._dec) {
      if (performance.now() >= deadline)
        throw new Error("SIXEL decoder initialization timed out");
      await new Promise((resolve) => setTimeout(resolve, 5));
    }
  })();
  const kitty = new KittyAddon(readFile);
  term.loadAddon(kitty);
  return {
    images,
    kitty,
    ready,
    reset: () => {
      images.reset();
      kitty.reset();
    },
  };
}
