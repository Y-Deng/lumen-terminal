// Real child process used by the multiplexer smoke test; no renderer mocks.
import { execFileSync } from "node:child_process";
import { writeFileSync, writeSync } from "node:fs";
let [protocol, cli, png, events] = process.argv.slice(2);
process.stdin.setRawMode(true);
process.stdin.resume();
const record = (s) => writeFileSync(events, s);
const output = (data) => writeSync(1, data);
function draw() {
  const geometryPath = events + `.${protocol}.geometry.json`;
  writeFileSync(
    geometryPath,
    JSON.stringify({ cols: process.stdout.columns, rows: process.stdout.rows }),
  );
  output("\x1b[0m\x1b[2J\x1b[H\x1b[?25l");
  if (protocol === "blank") {
    output("Adjacent pane: graphics must stay outside this area.\r\n");
    return;
  }
  output(
    `Lumen + Zellij / ${protocol}\r\nActual terminal protocol image\r\n\r\n`,
  );
  const packet = execFileSync(cli, [
    "image",
    png,
    "--protocol",
    protocol,
    "--width",
    "28",
  ]);
  writeFileSync(events + ".sent.bin", packet);
  output(packet);
  record("displayed");
}
process.stdin.on("data", (bytes) => {
  for (const key of bytes.toString()) {
    if (key === "q") process.exit(0);
    if (key === "c") {
      output("\x1b_Ga=d,d=A,q=2\x1b\\\x1b[2J\x1b[H");
      record("cleared");
    }
    if (key === "r") draw();
    if (key === "k" || key === "x") {
      protocol = key === "k" ? "kitty" : "sixel";
      draw();
    }
    if (key === "s") {
      output(`\x1b[${process.stdout.rows};1H` + "\r\n".repeat(3));
      record("scrolled");
    }
  }
});
process.stdout.on("resize", () => draw());
draw();
