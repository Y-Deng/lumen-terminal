// Test-only Vite entry; never included in the desktop production entry point.
import { Terminal } from "@xterm/xterm";
import { RichAddon } from "../src/RichAddon";
import "@xterm/xterm/css/xterm.css";
import "../src/styles.css";

const term = new Terminal({ cols: 100, rows: 24, allowProposedApi: true });
term.open(document.getElementById("terminal")!);
const addon = new RichAddon();
term.loadAddon(addon);
const harness = {
  write: (data: string) =>
    new Promise<void>((resolve) => term.write(data, resolve)),
  frame: (frame: unknown) => {
    const encoded = btoa(
      String.fromCharCode(...new TextEncoder().encode(JSON.stringify(frame))),
    );
    return harness.write(`\x1b]777;lumen;${encoded}\x07`);
  },
  input: () => term.input("i", true),
  resize: () => term.resize(80, 24),
  clear: () => addon.clear(),
};
declare global {
  interface Window {
    richHarness: typeof harness;
  }
}
window.richHarness = harness;
