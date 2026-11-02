// Stage a built compatibility variant, collect licenses and source provenance.
import { execFileSync } from "node:child_process";
import {
  mkdir,
  cp,
  readFile,
  readdir,
  stat,
  writeFile,
} from "node:fs/promises";
import { resolve, join, dirname } from "node:path";
import { createHash } from "node:crypto";
const root = resolve(import.meta.dirname, "..");
const source = resolve(
  process.argv[2] || "../../work/zellij-0.45.1/source/zellij-0.45.1",
);
const destination = join(root, "runtime/zellij");
await mkdir(destination, { recursive: true });
await cp(
  join(source, "target/release/zellij.exe"),
  join(destination, "zellij.exe"),
);
await cp(join(root, "runtime/conpty"), join(destination, "conpty"), {
  recursive: true,
});
await cp(join(source, "LICENSE.md"), join(destination, "LICENSE.md"));
await cp(join(source, "Cargo.lock"), join(destination, "Cargo.lock"));
await cp(join(root, "compat"), join(destination, "compat"), {
  recursive: true,
});
await cp(
  join(root, "src-tauri/src/conpty_runtime.rs"),
  join(destination, "compat/conpty_runtime.rs"),
);
const which = (tool) =>
  execFileSync("rustup", ["which", "--toolchain", "1.95.0", tool], {
    encoding: "utf8",
    windowsHide: true,
  }).trim();
const metadata = JSON.parse(
  execFileSync(
    which("cargo"),
    [
      "metadata",
      "--format-version",
      "1",
      "--no-default-features",
      "--filter-platform",
      "x86_64-pc-windows-msvc",
    ],
    {
      cwd: source,
      env: { ...process.env, RUSTC: which("rustc") },
      encoding: "utf8",
      maxBuffer: 32 * 1024 * 1024,
      windowsHide: true,
    },
  ),
);
const inventory = [];
for (const pkg of metadata.packages) {
  if (!pkg.source) continue;
  const folder = dirname(pkg.manifest_path),
    target = join(destination, "third-party", `${pkg.name}-${pkg.version}`);
  const files = (await readdir(folder)).filter((s) =>
    /^(licen[cs]e|copying|notice|copyright)([._-]|$)/i.test(s),
  );
  if (pkg.license_file) files.push(pkg.license_file);
  const copied = [];
  for (const file of new Set(files)) {
    const full = resolve(folder, file);
    if (!(await stat(full)).isFile()) continue;
    await mkdir(target, { recursive: true });
    await cp(full, join(target, file.replaceAll(/[\\/]/g, "_")));
    copied.push(file);
  }
  inventory.push({
    name: pkg.name,
    version: pkg.version,
    license: pkg.license,
    copied,
  });
}
await writeFile(
  join(destination, "license-inventory.json"),
  JSON.stringify(inventory, null, 2),
);
await writeFile(
  join(destination, "provenance.json"),
  JSON.stringify(
    {
      version: "0.45.1",
      variant:
        "Lumen Windows ConPTY/output serialization, SIXEL lifetime and Kitty crop/zoom cache fixes (not an official Zellij binary)",
      sourceUrl:
        "https://github.com/zellij-org/zellij/archive/refs/tags/v0.45.1.zip",
      sourceSha256:
        "28e69e859dfa8abacc06ab7a687ea90fa04d4729f2ad3231618aa655a47ee483",
      patches: [
        "compat/zellij-windows-conpty.patch",
        "compat/zellij-sixel-replacement.patch",
        "compat/zellij-kitty-crop.patch",
        "compat/zellij-windows-output-lock.patch",
      ],
      kittyBackport: {
        reference: "https://github.com/zellij-org/zellij/pull/5623",
        commit: "03a8570c237b7f4e56fd4c213e9fd68ca42bdd3b",
        additionalChanges:
          "Include scaled pixel size in cache keys; delete old image-scoped placement when changing host image ID",
      },
      runtimeSource: "compat/conpty_runtime.rs",
      binarySha256: createHash("sha256")
        .update(await readFile(join(destination, "zellij.exe")))
        .digest("hex"),
      features: "no-default-features; no web server",
    },
    null,
    2,
  ),
);
console.log(
  `Staged Zellij compatibility variant and ${inventory.length} dependency licenses at ${destination}`,
);
