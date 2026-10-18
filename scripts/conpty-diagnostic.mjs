import { execFileSync } from "node:child_process";
import { mkdir, writeFile, readFile } from "node:fs/promises";
import { resolve } from "node:path";
import { createHash } from "node:crypto";
const output = resolve("native-test-results/conpty");
await mkdir(output, { recursive: true });
execFileSync(
  "cargo",
  [
    "build",
    "--offline",
    "--manifest-path",
    "src-tauri/Cargo.toml",
    "--example",
    "conpty_probe",
  ],
  { stdio: "inherit", windowsHide: true },
);
const exe = resolve("src-tauri/target/debug/examples/conpty_probe.exe");
const dll = resolve("runtime/conpty/conpty.dll");
const run = (args) =>
  execFileSync(exe, args, {
    encoding: "utf8",
    windowsHide: true,
    timeout: 120000,
  })
    .trim()
    .split(/\r?\n/)
    .map((s) => JSON.parse(s));
const system = run([]),
  bundled = run([dll]);
const report = {
  date: new Date().toISOString(),
  runtime: JSON.parse(await readFile("runtime/conpty/provenance.json", "utf8")),
  dllSha256: createHash("sha256")
    .update(await readFile(dll))
    .digest("hex"),
  system,
  bundled,
};
await writeFile(
  resolve(output, "result.json"),
  JSON.stringify(report, null, 2),
);
console.log(JSON.stringify(report, null, 2));
if (
  bundled.length !== 6 ||
  bundled.some((row) => !row.done || !row.kitty || !row.sixel)
)
  throw new Error("Bundled ConPTY did not preserve both graphics protocols");
// System versions differ across machines. Record its result, do not require
// it to fail on newer Windows builds where Microsoft may fix passthrough.
