// Assembly only: does not install runtimes or overwrite an existing release.
import {
  cp,
  mkdir,
  readFile,
  readdir,
  stat,
  writeFile,
} from "node:fs/promises";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { dirname, join, resolve } from "node:path";
import {
  yaziVersion,
  yaziArchive,
  yaziHashes,
  yaziAssets,
  mimeCommit,
} from "./yazi-runtime.mjs";

const pkg = JSON.parse(await readFile("package.json", "utf8"));
const unit = JSON.parse(
  await readFile("native-test-results/unit-result.json", "utf8"),
);
const browser = JSON.parse(
  await readFile("native-test-results/browser-result.json", "utf8"),
);
if (
  !unit.success ||
  unit.numPassedTests < 68 ||
  browser.stats.expected < 63 ||
  browser.stats.unexpected ||
  browser.stats.skipped ||
  browser.stats.flaky
)
  throw new Error(
    "Unit/browser acceptance must pass before assembling a release",
  );
const destination = resolve(`../Lumen-${pkg.version}-windows-x64`);
for (const [file, count] of [
  ["result.json", 7],
  ["rich/result.json", 9],
  ["graphics/result.json", 10],
  ["advanced/result.json", 4],
  ["floating/result.json", 12],
  ["layout/result.json", 14],
  ["nvim-command/result.json", 11],
  ["compact/result.json", 12],
  ["exit/result.json", 8],
  ["yazi-command/result.json", 10],
]) {
  const result = JSON.parse(
    await readFile(join("native-test-results", file), "utf8"),
  );
  if (result.passed.length < count || /PAGE ERROR:/.test(result.logs || ""))
    throw new Error(`Native acceptance incomplete: ${file}`);
}
await stat("runtime/conpty/conpty.dll");
await stat("runtime/conpty/OpenConsole.exe");

const runtime = resolve(
  process.env.LUMEN_NVIM_RUNTIME || "../../work/nvim-runtime/nvim-win64",
);
const license = resolve(runtime, "../LICENSE.txt");
await stat(join(runtime, "bin/nvim.exe"));
await stat(license);
const floating = JSON.parse(
  await readFile("native-test-results/floating/result.json", "utf8"),
);
const currentHash = createHash("sha256")
  .update(await readFile("src-tauri/target/release/lumen-terminal.exe"))
  .digest("hex");
if (floating.appHash !== currentHash)
  throw new Error("Floating acceptance is stale: executable changed");
const layout = JSON.parse(
  await readFile("native-test-results/layout/result.json", "utf8"),
);
if (layout.appHash !== currentHash)
  throw new Error("Workspace/layout acceptance is stale: executable changed");
const compact = JSON.parse(
  await readFile("native-test-results/compact/result.json", "utf8"),
);
if (compact.appHash !== currentHash)
  throw new Error("Compact keyboard acceptance is stale: executable changed");
const exit = JSON.parse(
  await readFile("native-test-results/exit/result.json", "utf8"),
);
if (exit.appHash !== currentHash)
  throw new Error("Shell exit acceptance is stale: executable changed");
const yazi = JSON.parse(
  await readFile("native-test-results/yazi-command/result.json", "utf8"),
);
const digest = async (path) =>
  createHash("sha256")
    .update(await readFile(path))
    .digest("hex");
if (
  yazi.appHash !== currentHash ||
  yazi.launcherHash !== (await digest("src-tauri/target/release/yazi.exe")) ||
  yazi.runtimeHash !== yaziHashes["yazi.exe"]
)
  throw new Error("Yazi command acceptance is stale");
for (const [name, hash] of Object.entries(yaziHashes))
  if ((await digest(join("runtime/yazi", name))) !== hash)
    throw new Error(`Yazi binary hash mismatch: ${name}`);
for (const [name, , hash] of yaziAssets)
  if ((await digest(join("runtime", name))) !== hash)
    throw new Error(`Yazi asset hash mismatch: ${name}`);
const nvimCommand = JSON.parse(
  await readFile("native-test-results/nvim-command/result.json", "utf8"),
);
const launcherHash = createHash("sha256")
  .update(await readFile("src-tauri/target/release/nvim.exe"))
  .digest("hex");
if (
  nvimCommand.appHash !== currentHash ||
  nvimCommand.launcherHash !== launcherHash
)
  throw new Error(
    "nvim command acceptance is stale: application or launcher changed",
  );
await mkdir(destination); // Deliberately fail if the release already exists.
await cp(
  "src-tauri/target/release/lumen-terminal.exe",
  join(destination, "Lumen.exe"),
);
await cp(
  "src-tauri/target/release/lumen-cli.exe",
  join(destination, "lumen-cli.exe"),
);
await mkdir(join(destination, "bin"));
await cp(
  "src-tauri/target/release/nvim.exe",
  join(destination, "bin/nvim.exe"),
);
await cp(
  "src-tauri/target/release/yazi.exe",
  join(destination, "bin/yazi.exe"),
);
for (const dir of ["integrations", "examples"])
  await cp(dir, join(destination, dir), { recursive: true });
await cp("runtime/conpty", join(destination, "conpty"), { recursive: true });
await cp("runtime/yazi", join(destination, "yazi"), { recursive: true });
await cp(
  "runtime/yazi-mime",
  join(destination, "integrations/yazi/plugins/mime-ext.yazi"),
  { recursive: true },
);

await cp(runtime, join(destination, "nvim"), { recursive: true });
await cp(license, join(destination, "nvim/LICENSE.txt"));
await cp("README.md", join(destination, "README.md"));
await cp("packaging/开始使用.txt", join(destination, "开始使用.txt"));
await cp(
  "native-test-results/rich/cli-image.png",
  join(destination, "examples/inline-image.png"),
);
await mkdir(join(destination, "screenshots"));
await mkdir(join(destination, "test-evidence"), { recursive: true });
await cp(
  "native-test-results/yazi-command/result.json",
  join(destination, "test-evidence/yazi-command.json"),
);
for (const name of [
  "01-bundled-yazi-png.png",
  "02-bundled-yazi-jpeg.png",
  "03-yazi-tiled.png",
])
  await cp(
    join("native-test-results/yazi-command", name),
    join(destination, "screenshots", name),
  );
await cp(
  "native-test-results/exit/result.json",
  join(destination, "test-evidence/exit.json"),
);
for (const name of ["01-before-exit.png", "02-after-exit.png"])
  await cp(
    join("native-test-results/exit", name),
    join(destination, "screenshots", name),
  );
await cp(
  "native-test-results/compact/result.json",
  join(destination, "test-evidence/compact.json"),
);
for (const name of [
  "01-compact-single.png",
  "02-compact-images.png",
  "03-compact-nvim.png",
])
  await cp(
    join("native-test-results/compact", name),
    join(destination, "screenshots", name),
  );
for (const name of [
  "01-inline-formula.png",
  "02-inline-image.png",
  "03-nvim-split.png",
  "04-shell-inline-image.png",
]) {
  await cp(
    join("native-test-results/rich", name),
    join(destination, "screenshots", name),
  );
}
for (const name of [
  "01-cli-kitty.png",
  "01-cli-sixel.png",
  "02-yazi-kitty.png",
  "02-yazi-sixel.png",
]) {
  await cp(
    join("native-test-results/graphics", name),
    join(destination, "screenshots", name),
  );
}
await mkdir(join(destination, "test-evidence/graphics"), { recursive: true });
for (const name of [
  "result.json",
  "yazi-kitty-env.txt",
  "yazi-sixel-env.txt",
]) {
  await cp(
    join("native-test-results/graphics", name),
    join(destination, "test-evidence/graphics", name),
  );
}
await cp(
  "native-test-results/result.json",
  join(destination, "test-evidence/terminal.json"),
);
await cp(
  "native-test-results/rich/result.json",
  join(destination, "test-evidence/neovim-rich.json"),
);
for (const name of ["01-kitty-showcase.png", "02-theme-animation.png"])
  await cp(
    join("native-test-results/advanced", name),
    join(destination, "screenshots", name),
  );
await cp(
  "native-test-results/advanced/result.json",
  join(destination, "test-evidence/kitty-advanced.json"),
);
for (const name of ["unit-result.json", "browser-result.json"])
  await cp(
    join("native-test-results", name),
    join(destination, "test-evidence", name),
  );
await cp(
  "native-test-results/floating/result.json",
  join(destination, "test-evidence/floating.json"),
);
await cp(
  "native-test-results/layout/result.json",
  join(destination, "test-evidence/layout.json"),
);
await cp(
  "native-test-results/nvim-command/result.json",
  join(destination, "test-evidence/nvim-command.json"),
);
for (const name of ["01-command-formula.png", "02-command-image.png"])
  await cp(
    join("native-test-results/nvim-command", name),
    join(destination, "screenshots", name),
  );
for (const name of [
  "01-nested-images.png",
  "02-workspace-formula.png",
  "03-restored-layout.png",
])
  await cp(
    join("native-test-results/layout", name),
    join(destination, "screenshots", name),
  );
for (const name of ["01-floating-images.png", "02-floating-neovim.png"])
  await cp(
    join("native-test-results/floating", name),
    join(destination, "screenshots", name),
  );
await cp(
  "native-test-results/conpty/result.json",
  join(destination, "test-evidence/conpty.json"),
);
await cp(
  "native-test-results/rust-result.log",
  join(destination, "test-evidence/rust-result.log"),
);
// Preserve available license/notice files and exact package metadata, without
// claiming that automated collection replaces a distribution license review.
const inventory = [];
async function collect(kind, name, version, folder, declared, explicit) {
  const target = join(
    destination,
    "third-party",
    kind,
    `${name.replaceAll("/", "_")}-${version}`,
  );
  const files = (await readdir(folder)).filter((name) =>
    /^(licen[cs]e|copying|notice|copyright)([._-]|$)/i.test(name),
  );
  if (explicit) files.push(explicit);
  const copied = [];
  for (const file of new Set(files)) {
    const source = resolve(folder, file);
    if (!(await stat(source)).isFile()) continue;
    await mkdir(target, { recursive: true });
    await cp(source, join(target, file.replaceAll(/[\\/]/g, "_")));
    copied.push(file);
  }
  inventory.push({ kind, name, version, license: declared || null, copied });
}
const lock = JSON.parse(await readFile("package-lock.json", "utf8"));
for (const [path, meta] of Object.entries(lock.packages)) {
  if (!path || meta.dev) continue;
  try {
    const manifest = JSON.parse(
      await readFile(join(path, "package.json"), "utf8"),
    );
    await collect(
      "npm",
      manifest.name,
      manifest.version,
      resolve(path),
      manifest.license,
    );
  } catch (error) {
    if (error.code !== "ENOENT") throw error;
  }
}
const cargo = JSON.parse(
  execFileSync(
    "cargo",
    [
      "metadata",
      "--offline",
      "--filter-platform",
      "x86_64-pc-windows-msvc",
      "--format-version",
      "1",
      "--manifest-path",
      "src-tauri/Cargo.toml",
    ],
    { maxBuffer: 32 * 1024 * 1024, encoding: "utf8" },
  ),
);
for (const meta of cargo.packages) {
  if (!meta.source) continue;
  await collect(
    "cargo",
    meta.name,
    meta.version,
    dirname(meta.manifest_path),
    meta.license,
    meta.license_file,
  );
}
await mkdir(join(destination, "third-party"), { recursive: true });
await collect(
  "bundled",
  "yazi",
  yaziVersion,
  resolve("runtime/yazi"),
  "MIT; additional notices shipped",
  "LICENSE-ICONS",
);
await cp(
  "runtime/yazi/LICENSE-TERM",
  join(
    destination,
    "third-party/bundled",
    `yazi-${yaziVersion}`,
    "LICENSE-TERM",
  ),
);
await collect(
  "bundled",
  "mime-ext.yazi",
  mimeCommit,
  resolve("runtime/yazi-mime"),
  "MIT",
);
await writeFile(
  join(destination, "third-party/inventory.json"),
  JSON.stringify(inventory, null, 2),
);
const manifest = {
  version: pkg.version,
  neovim: "v0.12.6",
  conpty: "1.25.260930003",
  yazi: {
    version: yaziVersion,
    archive: yaziArchive,
    mimePluginCommit: mimeCommit,
  },
  windowManager:
    "Lumen split trees, workspaces, floating terminals and saved layouts; no Zellij dependency",
  files: {},
};
for (const name of [
  "Lumen.exe",
  "lumen-cli.exe",
  "bin/nvim.exe",
  "nvim/bin/nvim.exe",
  "integrations/nvim/lumen.lua",
  "integrations/nvim/bootstrap.lua",
  "conpty/conpty.dll",
  "conpty/OpenConsole.exe",
  "bin/yazi.exe",
  "yazi/yazi.exe",
  "yazi/ya.exe",
  "yazi/LICENSE",
  "yazi/LICENSE-ICONS",
  "yazi/LICENSE-TERM",
  "integrations/yazi/yazi.toml",
  "integrations/yazi/init.lua",
  "integrations/yazi/plugins/mime-ext.yazi/main.lua",
  "integrations/yazi/plugins/mime-ext.yazi/local.lua",
  "integrations/yazi/plugins/mime-ext.yazi/LICENSE",
]) {
  manifest.files[name] = createHash("sha256")
    .update(await readFile(join(destination, name)))
    .digest("hex");
}
await writeFile(
  join(destination, "manifest.json"),
  JSON.stringify(manifest, null, 2),
);
console.log(
  JSON.stringify(
    { destination, licenseInventory: inventory.length, ...manifest },
    null,
    2,
  ),
);
