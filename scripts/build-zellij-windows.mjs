// Build a clearly identified compatibility variant, never overwrite a user's
// installed Zellij/configuration. Requires Rust 1.95, MSVC and Git on Windows.
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdir, mkdtemp, readFile, writeFile, cp } from "node:fs/promises";
import { resolve, join, dirname } from "node:path";
const root = resolve(import.meta.dirname, "..");
const work = join(root, "runtime/downloads");
await mkdir(work, { recursive: true });
const version = "0.45.1";
const url = `https://github.com/zellij-org/zellij/archive/refs/tags/v${version}.zip`;
const sha256 =
  "28e69e859dfa8abacc06ab7a687ea90fa04d4729f2ad3231618aa655a47ee483";
const zip = join(work, `zellij-${version}-source.zip`);
let data = await readFile(zip).catch(() => undefined);
if (!data) {
  const response = await fetch(url);
  if (!response.ok) throw new Error(`HTTP ${response.status}`);
  data = Buffer.from(await response.arrayBuffer());
}
if (createHash("sha256").update(data).digest("hex") !== sha256)
  throw new Error("Zellij source checksum mismatch");
await writeFile(zip, data);
const extracted = await mkdtemp(join(work, "zellij-build-"));
const quote = (s) => "'" + s.replaceAll("'", "''") + "'";
execFileSync(
  "powershell.exe",
  [
    "-NoProfile",
    "-NonInteractive",
    "-Command",
    `Add-Type -AssemblyName System.IO.Compression.FileSystem; [IO.Compression.ZipFile]::ExtractToDirectory(${quote(zip)},${quote(extracted)})`,
  ],
  { windowsHide: true },
);
const source = join(extracted, `zellij-${version}`);
execFileSync(
  "git",
  [
    "apply",
    join(root, "compat/zellij-windows-conpty.patch"),
    join(root, "compat/zellij-sixel-replacement.patch"),
    join(root, "compat/zellij-kitty-crop.patch"),
    join(root, "compat/zellij-windows-output-lock.patch"),
  ],
  { cwd: source, stdio: "inherit", windowsHide: true },
);
await cp(
  join(root, "src-tauri/src/conpty_runtime.rs"),
  join(source, "zellij-server/src/conpty_runtime.rs"),
);
const which = (tool) =>
  execFileSync("rustup", ["which", "--toolchain", "1.95.0", tool], {
    encoding: "utf8",
    windowsHide: true,
  }).trim();
execFileSync(
  which("cargo"),
  ["build", "--locked", "--release", "--no-default-features", "-p", "zellij"],
  {
    cwd: source,
    env: {
      ...process.env,
      RUSTC: which("rustc"),
      AR: resolve(
        dirname(which("rustc")),
        "../lib/rustlib/x86_64-pc-windows-msvc/bin/llvm-ar.exe",
      ),
    },
    stdio: "inherit",
    windowsHide: true,
  },
);
execFileSync(
  process.execPath,
  [join(root, "scripts/stage-zellij-windows.mjs"), source],
  {
    stdio: "inherit",
    windowsHide: true,
  },
);
