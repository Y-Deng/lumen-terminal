// Non-destructive native release snapshot: all Git refs plus the tested portable.
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { copyFile, mkdir, readFile, stat, writeFile } from "node:fs/promises";
import { join, resolve } from "node:path";

const root = resolve(import.meta.dirname, "..");
const git = (...args) => execFileSync("git", args, {
  cwd: root, encoding: "utf8", windowsHide: true,
}).trim();
const ref = process.argv[2];
if (!/^iced-v\d+\.\d+\.\d+$/.test(ref ?? "")) {
  throw new Error("Usage: node tools/backup-native.mjs iced-vX.Y.Z");
}
if (git("status", "--porcelain")) throw new Error("Commit changes before backing up");
const commit = git("rev-parse", `${ref}^{commit}`);
let cargo;
try { cargo = git("show", `${ref}:Cargo.toml`); }
catch { cargo = git("show", `${ref}:native/Cargo.toml`); }
const version = cargo.match(/^version\s*=\s*"([^"]+)"/m)?.[1];
if (!version || ref !== `iced-v${version}`) throw new Error("Tag and native Cargo version differ");
const portableName = `Lumen-Iced-${version}-windows-x64.zip`;
const portable = resolve(root, "..", portableName);
const checksumFile = `${portable}.sha256`;
const expected = (await readFile(checksumFile, "utf8")).trim().split(/\s+/)[0].toLowerCase();
const hash = async (file) => createHash("sha256").update(await readFile(file)).digest("hex");
if (await hash(portable) !== expected) throw new Error("Portable checksum mismatch");

const parent = resolve(root, "../backups");
await mkdir(parent, { recursive: true });
const stamp = new Date().toISOString().replaceAll(/[:.]/g, "-");
const destination = join(parent, `Lumen-Iced-${version}-${stamp}`);
await mkdir(destination); // fails rather than overwriting an earlier backup
const bundle = join(destination, "lumen-terminal.bundle");
git("bundle", "create", bundle, "--all");
git("bundle", "verify", bundle);
git("fsck", "--full");
const sourceName = `lumen-terminal-${ref}-source.zip`;
git("archive", "--format=zip", `--output=${join(destination, sourceName)}`,
  "--prefix=lumen-terminal/", ref);
await copyFile(portable, join(destination, portableName));
await copyFile(checksumFile, join(destination, `${portableName}.sha256`));

const files = {};
for (const name of ["lumen-terminal.bundle", sourceName, portableName, `${portableName}.sha256`]) {
  const file = join(destination, name);
  files[name] = { sha256: await hash(file), bytes: (await stat(file)).size };
}
const manifest = {
  createdAt: new Date().toISOString(), ref, commit, version,
  remote: git("remote", "get-url", "origin"), files,
};
await writeFile(join(destination, "backup.json"), JSON.stringify(manifest, null, 2) + "\n");
console.log(JSON.stringify({ destination, ...manifest }, null, 2));
