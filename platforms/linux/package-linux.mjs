// Assemble an independent Linux preview. No installation or system configuration.
import { cp, mkdir, readFile, readdir, stat, writeFile } from "node:fs/promises";
import { execFileSync } from "node:child_process";
import { basename, dirname, join, relative, resolve } from "node:path";
import { root, sha256, sourceFingerprint } from "../../tools/integrity.mjs";

if (process.platform !== "linux" || process.arch !== "x64")
  throw Error("Linux x86_64 assembly only");
const manifest = join(root, "apps/lumen-rune/Cargo.toml");
const version = (await readFile(manifest, "utf8"))
  .match(/^version = "([^"]+)"/m)[1];
const runtime = resolve(process.argv[2] || join(root, "runtime/linux-x64"));
const destination = resolve(process.argv[3] || join(root, `../Lumen-Rune-${version}-linux-x64`));
if (await stat(destination).then(() => true, () => false))
  throw Error("Choose a NEW destination; existing packages are never overwritten");
const fingerprint = () => sourceFingerprint({runeOnly: true});
const source = await fingerprint();
const pins = JSON.parse(await readFile(join(root, "platforms/linux/runtime.lock.json")));
if (JSON.stringify(JSON.parse(await readFile(join(runtime, "runtime-lock.json")))) !== JSON.stringify(pins))
  throw Error("Runtime pins do not match source; run prepare-linux.py");
const runtimeFiles = JSON.parse(await readFile(join(runtime, "runtime-files.json")));
for (const [file, expected] of Object.entries(runtimeFiles)) {
  if (sha256(await readFile(join(runtime, file))) !== expected)
    throw Error(`Staged runtime modified: ${file}`);
}
for (const file of ["nvim/bin/nvim", "yazi/yazi", "yazi/ya", "fonts/NotoSansCJKsc-Regular.otf"])
  await stat(join(runtime, file));

// Build both workspaces even if their target directories happen to coincide.
function build(toolchain, path, targets) {
  const flags = ["--locked", "--offline", "--manifest-path", path];
  execFileSync("cargo", [toolchain, "build", "--release", ...flags, ...targets, "-j", "4"],
    {cwd: root, stdio: "inherit"});
  return JSON.parse(execFileSync("cargo", [toolchain, "metadata", ...flags,
    "--format-version", "1", "--filter-platform", "x86_64-unknown-linux-gnu"],
    {cwd: root, encoding: "utf8", maxBuffer: 32 * 1024 * 1024}));
}
execFileSync(process.execPath, [join(root, "apps/lumen-rune/prepare.mjs"), "--offline"], {stdio: "inherit"});
const shared = build("+1.91.1", join(root, "Cargo.toml"), ["-p", "lumen-media", "-p", "lumen-tools", "-p", "lumen-launchers"]);
const app = build("+1.99.1", manifest, ["--bins"]);
const programs = [
  [app, "lumen-rune", "lumen-rune"], [app, "lumen-preview", "bin/lumen-preview"],
  [shared, "lumen-nvim", "bin/nvim"], [shared, "lumen", "bin/lumen"],
  [shared, "lumen-plugin", "bin/lumen-plugin"], [shared, "lumen-plugin", "bin/yazi"],
  [shared, "lumen-yazi", "extensions/yazi/bin/adapter"], [shared, "lumen-media", "bin/lumen-media"],
  [shared, "lumen-rich", "bin/lumen-rich"],
].map(([meta, name, target]) => [join(meta.target_directory, "release", name), target]);
for (const [file] of programs) await stat(file);

await mkdir(destination);
const yazi = join(destination, "extensions/yazi");
await mkdir(join(yazi, "bin"), {recursive:true});
await cp(join(root, "extensions/yazi/plugin.unix.json"), join(yazi, "plugin.json"));
await cp(join(runtime, "yazi"), join(yazi, "yazi"), {recursive:true});
await cp(join(root, "integrations/yazi"), join(yazi, "integrations/yazi"), {recursive:true});
for (const folder of ["nvim", "plugins", "fonts", "third-party"])
  await cp(join(runtime, folder), join(destination, folder), { recursive: true });
await cp(join(root, "integrations"), join(destination, "integrations"),
  { recursive: true, filter: source => !["yazi", "sdk"].some(name=>source===join(root,"integrations",name)) });
await cp(join(root, "assets/tex-colors.json"), join(destination, "integrations/nvim/tex-colors.json"));
await cp(join(root, "apps/lumen-rune/sample.md"), join(destination, "sample.md"));
await cp(join(runtime, "integrations/yazi/plugins"), join(yazi, "integrations/yazi/plugins"), { recursive: true });
await cp(join(root, "examples"), join(destination, "examples"), { recursive: true });
await cp(join(root, "platforms/linux/README.md"), join(destination, "README.md"));
await cp(join(root, "platforms/linux/runtime.lock.json"), join(destination, "runtime-lock.json"));
await mkdir(join(destination, "bin"));
for (const [binary, target] of programs) {
  const output = join(destination, target);
  await cp(binary, output);
  execFileSync("strip", ["--strip-debug", output]);
}
await writeFile(join(destination, "lumen.desktop"), `[Desktop Entry]
Type=Application
Name=Lumen Rune
Comment=Native terminal with inline math and media
Exec=lumen-rune
Icon=lumen-rune
Terminal=false
Categories=System;TerminalEmulator;
`);
await cp(join(root, "assets/icons/lumen.png"), join(destination, "lumen-rune.png"));
await cp(join(root, "integrations/sdk"), join(destination, "sdk"), {recursive:true});
await cp(join(root, "platforms/linux/install-linux.sh"), join(destination, "install.sh"));

const upstream = join(root, "runtime/lumen-rune-src-521264d");
const names = execFileSync("git", ["ls-files", "-z"], {cwd: upstream, encoding: "utf8", maxBuffer: 32 * 1024 * 1024});
for (const file of names.split("\0")) {
  if (/^(licen[sc]e|notice|ofl\.txt|copying)/i.test(basename(file)))
    await cp(join(upstream, file), join(destination, "third-party/rune", file));
}
await cp(join(root, "apps/lumen-rune/fonts/LICENSE-NerdFonts.txt"), join(destination, "third-party/rune-fonts/LICENSE-NerdFonts.txt"));
const dependencies = new Map();
for (const metadata of [shared, app]) {
  const included = new Set(metadata.resolve.nodes.map(n => n.id));
  for (const p of metadata.packages)
    if (p.source && included.has(p.id)) dependencies.set(p.id, p);
}
const inventory = [];
for (const p of dependencies.values()) {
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
if (source !== await fingerprint()) throw Error("Source changed during assembly");
await writeFile(join(destination, "manifest.json"), JSON.stringify({
  version, channel: "rune-preview", platform: "linux-x64",
  backend: "Rune + MiTeX/Typst",
  sourceSha256: source, files,
}, null, 2));
console.log(JSON.stringify({ destination, version, files: Object.keys(files).length }));
