// Download only the pinned Microsoft redistributable; no system/PATH changes.
import { mkdir, readFile, writeFile, cp, mkdtemp } from "node:fs/promises";
import { createHash } from "node:crypto";
import { execFileSync } from "node:child_process";
import { resolve, join } from "node:path";
const version = "1.25.260930003";
if (process.platform !== "win32" || process.arch !== "x64")
  throw new Error(
    "This preparation script currently packages Windows x64 only",
  );
const sha256 =
  "02b07b349af66d801159bdf9e440d4a1ce78bb951f37fc8609731665afdae7ee";
const root = resolve(import.meta.dirname, "../..");
const destination = join(root, "runtime/windows/conpty");
const work = join(root, "runtime/windows/downloads");
await mkdir(work, { recursive: true });
const zip = join(work, `conpty-${version}.zip`);
let data = await readFile(zip).catch(() => undefined);
const url = `https://api.nuget.org/v3-flatcontainer/microsoft.windows.console.conpty/${version}/microsoft.windows.console.conpty.${version}.nupkg`;
if (!data) {
  const response = await fetch(url);
  if (!response.ok) throw new Error(`Download failed: ${response.status}`);
  data = Buffer.from(await response.arrayBuffer());
}
if (createHash("sha256").update(data).digest("hex") !== sha256)
  throw new Error("ConPTY archive hash mismatch");
await writeFile(zip, data);
const extracted = await mkdtemp(join(work, "extract-"));
const quote = (s) => "'" + s.replaceAll("'", "''") + "'";
execFileSync(
  "powershell.exe",
  [
    "-NoProfile",
    "-NonInteractive",
    "-Command",
    `Add-Type -AssemblyName System.IO.Compression.FileSystem; [IO.Compression.ZipFile]::ExtractToDirectory(${quote(zip)}, ${quote(extracted)})`,
  ],
  { windowsHide: true },
);
await mkdir(destination, { recursive: true });
await cp(
  join(extracted, "runtimes/win-x64/native/conpty.dll"),
  join(destination, "conpty.dll"),
);
await cp(
  join(extracted, "build/native/runtimes/x64/OpenConsole.exe"),
  join(destination, "OpenConsole.exe"),
);
await writeFile(
  join(destination, "provenance.json"),
  JSON.stringify(
    { version, url, sha256, license: "MIT", architecture: "x64" },
    null,
    2,
  ),
);
console.log(`Prepared Microsoft ConPTY ${version} at ${destination}`);
