// Pinned third-party assets only; never installs globally or changes PATH.
import { mkdir, readFile, writeFile, cp, mkdtemp } from "node:fs/promises";
import { createHash } from "node:crypto";
import { resolve, join, dirname } from "node:path";
import { execFileSync } from "node:child_process";
import {
  yaziVersion,
  yaziArchive,
  yaziHashes,
  yaziAssets,
} from "./yazi-runtime.mjs";
const hash = (data) => createHash("sha256").update(data).digest("hex");
async function checkedFile(path, url, expected, cached) {
  let data = await readFile(path).catch(() => null);
  if (data) {
    if (hash(data) !== expected)
      throw new Error(`Refusing to overwrite changed asset: ${path}`);
    return;
  }
  data = cached ? await readFile(cached).catch(() => null) : null;
  if (!data || hash(data) !== expected) {
    try {
      const response = await fetch(url);
      if (!response.ok) throw new Error(`${response.status}: ${url}`);
      data = Buffer.from(await response.arrayBuffer());
    } catch {
      // Windows curl also supports the user's configured proxy environment.
      data = execFileSync(
        "curl.exe",
        ["--fail", "--location", "--silent", "--show-error", url],
        { windowsHide: true, maxBuffer: 64 * 1024 * 1024 },
      );
    }
  }
  if (hash(data) !== expected)
    throw new Error(`Download hash mismatch: ${url}`);
  await mkdir(dirname(path), { recursive: true });
  await writeFile(path, data, { flag: "wx" });
}
const downloads = resolve("runtime/windows/downloads");
await mkdir(downloads, { recursive: true });
const zip = join(downloads, `yazi-${yaziVersion}-windows-x64.zip`);
await checkedFile(
  zip,
  yaziArchive.url,
  yaziArchive.sha256,
  resolve("../../work/yazi-runtime/windows/yazi.zip"),
);
let ready = true;
for (const [file, expected] of Object.entries(yaziHashes)) {
  const data = await readFile(join("runtime/windows/yazi", file)).catch(() => null);
  if (!data) ready = false;
  else if (hash(data) !== expected)
    throw new Error(`Changed Yazi binary: ${file}`);
}
if (!ready) {
  const unpack = await mkdtemp(join(downloads, "yazi-unpack-"));
  const ps = (s) => "'" + s.replaceAll("'", "''") + "'";
  execFileSync(
    "powershell.exe",
    [
      "-NoProfile",
      "-Command",
      `Add-Type -AssemblyName System.IO.Compression.FileSystem\n[IO.Compression.ZipFile]::ExtractToDirectory(${ps(zip)}, ${ps(unpack)})`,
    ],
    { windowsHide: true },
  );
  const source = join(unpack, "yazi-x86_64-pc-windows-msvc");
  for (const [file, expected] of Object.entries(yaziHashes))
    if (hash(await readFile(join(source, file))) !== expected)
      throw new Error(`Archive binary mismatch: ${file}`);
  await mkdir("runtime/windows/yazi", { recursive: true });
  for (const file of ["yazi.exe", "ya.exe", "LICENSE", "README.md"])
    await cp(join(source, file), join("runtime/windows/yazi", file), {
      force: false,
      errorOnExist: true,
    });
}
for (const [path, url, sha256] of yaziAssets) {
  const file = path.split("/").at(-1);
  await checkedFile(
    join("runtime", path),
    url,
    sha256,
    resolve(
      "../../work/yazi-bundle-pins",
      path === "yazi-mime/LICENSE" ? "mime-LICENSE" : file,
    ),
  );
}
console.log(
  `Pinned Yazi ${yaziVersion} and MIME plugin verified; no global installation.`,
);
