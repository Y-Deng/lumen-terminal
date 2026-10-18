// Non-destructive snapshot: source/history plus the already verified portable.
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { readFile, writeFile, mkdir, copyFile, stat } from "node:fs/promises";
import { resolve, join } from "node:path";

const root = resolve(import.meta.dirname, "..");
const git = (...args) => execFileSync("git", args, {
  cwd: root, encoding: "utf8", windowsHide: true,
}).trim();
const ref = process.argv[2] || "v0.10.0";
if (!/^v\d+\.\d+\.\d+(?:-[\w.-]+)?$/.test(ref)) throw new Error("Expected a release tag");
if (git("status", "--porcelain")) throw new Error("Commit changes before backing up");
const commit = git("rev-parse", `${ref}^{commit}`);
const pkg = JSON.parse(git("show", `${ref}:package.json`));
const portableName = `Lumen-${pkg.version}-windows-x64.zip`;
const portable = resolve(root, "..", portableName);
const expected = (await readFile(`${portable}.sha256`, "utf8")).split(/\s/)[0].toLowerCase();
const hash = async (file) => createHash("sha256").update(await readFile(file)).digest("hex");
if (await hash(portable) !== expected) throw new Error("Portable checksum mismatch");
const parent = resolve(root, "../backups");
await mkdir(parent, { recursive: true });
const destination = join(parent, `Lumen-${ref}-${new Date().toISOString().replaceAll(/[:.]/g, "-")}`);
await mkdir(destination); // never overwrite an earlier backup
const bundle = join(destination, "lumen-terminal.bundle");
git("bundle", "create", bundle, "--all");
git("bundle", "verify", bundle);
git("fsck", "--full");
const sourceName = `lumen-terminal-${ref}-source.zip`;
git("archive", "--format=zip", `--output=${join(destination, sourceName)}`, "--prefix=lumen-terminal/", ref);
await copyFile(portable, join(destination, portableName));
await copyFile(`${portable}.sha256`, join(destination, `${portableName}.sha256`));
const files = {};
for (const name of ["lumen-terminal.bundle", sourceName, portableName, `${portableName}.sha256`]) {
  const file = join(destination, name);
  files[name] = { sha256: await hash(file), bytes: (await stat(file)).size };
}
const manifest = { createdAt: new Date().toISOString(), ref, commit, files };
await writeFile(join(destination, "backup.json"), JSON.stringify(manifest, null, 2) + "\n");
console.log(JSON.stringify({ destination, ...manifest }, null, 2));
