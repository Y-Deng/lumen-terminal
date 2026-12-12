// Assemble an independent Linux preview. No installation or system configuration.
import { cp, mkdir, readFile, readdir, stat, writeFile } from "node:fs/promises";
import { execFileSync } from "node:child_process";
import { dirname, join, relative, resolve } from "node:path";
import { root, sha256, sourceFingerprint } from "../../tools/integrity.mjs";

if (process.platform !== "linux" || process.arch !== "x64")
  throw Error("Linux x86_64 assembly only");
const version = (await readFile(join(root, "Cargo.toml"), "utf8"))
  .match(/^version = "([^"]+)"/m)[1];
const runtime = resolve(process.argv[2] || join(root, "runtime/linux-x64"));
const destination = resolve(process.argv[3] || join(root, `../Lumen-Iced-${version}-linux-x64`));
if (await stat(destination).then(() => true, () => false))
  throw Error("Choose a NEW destination; existing packages are never overwritten");
// Refresh the incremental build to prevent packaging a stale executable.
execFileSync("cargo", ["build", "--release", "--locked", "--offline",
  "--workspace", "--manifest-path", join(root, "Cargo.toml"), "-j", "4"], { stdio: "inherit" });
const {target_directory} = JSON.parse(execFileSync("cargo", ["metadata", "--locked", "--no-deps",
  "--format-version", "1", "--manifest-path", join(root, "Cargo.toml")], {encoding:"utf8"}));
const binaries = join(target_directory, "release");
const source = await sourceFingerprint();
const pins = JSON.parse(await readFile(join(root, "platforms/linux/runtime.lock.json")));
if (JSON.stringify(JSON.parse(await readFile(join(runtime, "runtime-lock.json")))) !== JSON.stringify(pins))
  throw Error("Runtime pins do not match source; run prepare-linux.py");
const runtimeFiles = JSON.parse(await readFile(join(runtime, "runtime-files.json")));
for (const [file, expected] of Object.entries(runtimeFiles)) {
  if (sha256(await readFile(join(runtime, file))) !== expected)
    throw Error(`Staged runtime modified: ${file}`);
}
for (const file of ["lumen-iced", "lumen-media", "lumen-nvim", "lumen-yazi", "lumen"])
  await stat(join(binaries, file));
for (const file of ["nvim/bin/nvim", "yazi/yazi", "yazi/ya", "fonts/NotoSansCJKsc-Regular.otf"])
  await stat(join(runtime, file));

await mkdir(destination);
for (const folder of ["nvim", "yazi", "plugins", "fonts", "third-party"])
  await cp(join(runtime, folder), join(destination, folder), { recursive: true });
await cp(join(root, "integrations"), join(destination, "integrations"), { recursive: true });
await cp(join(runtime, "integrations/yazi/plugins"), join(destination, "integrations/yazi/plugins"), { recursive: true });
await cp(join(root, "examples"), join(destination, "examples"), { recursive: true });
await cp(join(root, "platforms/linux/README.md"), join(destination, "README.md"));
await cp(join(root, "platforms/linux/runtime.lock.json"), join(destination, "runtime-lock.json"));
await mkdir(join(destination, "bin"));
for (const [source, target] of [
  ["lumen-iced", "lumen-iced"], ["lumen-nvim", "bin/nvim"], ["lumen","bin/lumen"],
  ["lumen-yazi", "bin/yazi"], ["lumen-media", "bin/lumen-media"],
]) {
  const output = join(destination, target);
  await cp(join(binaries, source), output);
  execFileSync("strip", ["--strip-debug", output]);
}
await writeFile(join(destination, "lumen.desktop"), `[Desktop Entry]
Type=Application
Name=Lumen Iced
Comment=Native terminal with inline math and media
Exec=lumen-iced
Icon=lumen-iced
Terminal=false
Categories=System;TerminalEmulator;
`);
await cp(join(root, "assets/icons/lumen.png"), join(destination, "lumen-iced.png"));
await cp(join(root, "integrations/sdk"), join(destination, "sdk"), {recursive:true});
await cp(join(root, "platforms/linux/install-linux.sh"), join(destination, "install.sh"));

const metadata = JSON.parse(execFileSync("cargo", [
  "metadata", "--locked", "--offline", "--format-version", "1",
  "--filter-platform", "x86_64-unknown-linux-gnu",
  "--manifest-path", join(root, "Cargo.toml"),
], { encoding: "utf8", maxBuffer: 32 * 1024 * 1024 }));
const included = new Set(metadata.resolve.nodes.map(n => n.id));
const inventory = [];
for (const p of metadata.packages.filter(p => p.source && included.has(p.id))) {
  const folder = dirname(p.manifest_path);
  const names = (await readdir(folder)).filter(n => /^(licen[sc]e|copying|copyright|notice)([._-]|$)/i.test(n));
  if (p.license_file && !names.includes(p.license_file)) names.push(p.license_file);
  const output = join(destination, "third-party/native-cargo", `${p.name}-${p.version}`);
  await mkdir(output, { recursive: true });
  for (const name of names) {
    if (name.includes("..")) throw Error(`Unexpected license path: ${name}`);
    await cp(join(folder, name), join(output, name), { recursive: true });
  }
  inventory.push({ name: p.name, version: p.version, license: p.license, repository: p.repository, copied: names });
}
await writeFile(join(destination, "third-party/native-inventory.json"), JSON.stringify(inventory, null, 2));
const files = {};
async function visit(folder) {
  for (const e of await readdir(folder, { withFileTypes: true })) {
    const path = join(folder, e.name);
    if (e.isDirectory()) await visit(path);
    else if (e.isFile()) files[relative(destination, path)] = sha256(await readFile(path));
  }
}
await visit(destination);
if (source !== await sourceFingerprint()) throw Error("Source changed during assembly");
await writeFile(join(destination, "manifest.json"), JSON.stringify({
  version, channel: "iced-native-preview", platform: "linux-x64",
  backend: "Iced/wgpu + MiTeX/Typst; no WebView",
  sourceSha256: source, files,
}, null, 2));
console.log(JSON.stringify({ destination, version, files: Object.keys(files).length }));
