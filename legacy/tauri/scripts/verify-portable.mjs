// Run the existing real desktop acceptance against an assembled release, never
// the development executable. No download, global configuration or installation.
import { execFileSync } from "node:child_process";
import { readFile, writeFile, cp, mkdir } from "node:fs/promises";
import { resolve, join } from "node:path";
import { createHash } from "node:crypto";
const pkg = JSON.parse(await readFile("package.json", "utf8"));
const release = resolve(
  process.argv[2] || `../Lumen-${pkg.version}-windows-x64`,
);
const manifest = JSON.parse(
  await readFile(join(release, "manifest.json"), "utf8"),
);
for (const [file, hash] of Object.entries(manifest.files)) {
  const actual = createHash("sha256")
    .update(await readFile(join(release, file)))
    .digest("hex");
  if (actual !== hash) throw new Error(`Release hash mismatch: ${file}`);
}
const env = {
  ...process.env,
  LUMEN_APP: join(release, "Lumen.exe"),
};
delete env.LUMEN_NVIM;
delete env.LUMEN_DISABLE_SIXEL;
delete env.LUMEN_ZELLIJ_RESULTS;
delete env.LUMEN_ZELLIJ_PROTOCOLS;
const checks = [];
const evidence = join(release, "test-evidence/portable");
await mkdir(evidence, { recursive: true });
for (const [script, result, kittyOnly] of [
  ["native-smoke.mjs", "result.json", false],
  ["rich-native-smoke.mjs", "rich/result.json", false],
  ["graphics-native-smoke.mjs", "graphics/result.json", false],
  ["graphics-advanced-native-smoke.mjs", "advanced/result.json", false],
  ["floating-native-smoke.mjs", "floating/result.json", false],
  ["layout-native-smoke.mjs", "layout/result.json", false],
  ["nvim-command-native-smoke.mjs", "nvim-command/result.json", false],
  ["compact-native-smoke.mjs", "compact/result.json", false],
  ["exit-native-smoke.mjs", "exit/result.json", false],
  ["yazi-command-native-smoke.mjs", "yazi-command/result.json", false],
]) {
  execFileSync(process.execPath, [join("scripts", script)], {
    env: kittyOnly ? { ...env, LUMEN_DISABLE_SIXEL: "1" } : env,
    windowsHide: true,
    stdio: "inherit",
    timeout: 180000,
  });
  const data = JSON.parse(
    await readFile(join("native-test-results", result), "utf8"),
  );
  const minimum = {
    "result.json": 7,
    "rich/result.json": 9,
    "graphics/result.json": 10,
    "advanced/result.json": 4,
    "floating/result.json": 12,
    "layout/result.json": 14,
    "nvim-command/result.json": 11,
    "compact/result.json": 12,
    "exit/result.json": 8,
    "yazi-command/result.json": 10,
  }[result];
  if (data.passed.length < minimum)
    throw new Error(`Missing checks: ${result}`);
  if (data.failures?.length || /PAGE ERROR:/.test(data.logs || ""))
    throw new Error(`Acceptance failed: ${result}`);
  if (
    [
      "floating-native-smoke.mjs",
      "layout-native-smoke.mjs",
      "nvim-command-native-smoke.mjs",
      "compact-native-smoke.mjs",
      "exit-native-smoke.mjs",
      "yazi-command-native-smoke.mjs",
    ].includes(script) &&
    data.appHash !== manifest.files["Lumen.exe"]
  )
    throw new Error(
      "Window/workspace tests did not use the assembled executable",
    );
  if (
    result === "nvim-command/result.json" &&
    data.launcherHash !== manifest.files["bin/nvim.exe"]
  )
    throw new Error("nvim command tests did not use the assembled launcher");
  checks.push({ script, kittyOnly, passed: data.passed.length });
  if (
    result === "yazi-command/result.json" &&
    (data.launcherHash !== manifest.files["bin/yazi.exe"] ||
      data.runtimeHash !== manifest.files["yazi/yazi.exe"])
  )
    throw new Error("Yazi tests did not use the assembled launcher/runtime");
  await cp(
    join("native-test-results", result),
    join(
      evidence,
      result === "result.json"
        ? "terminal-result.json"
        : result.replaceAll("/", "-"),
    ),
  );
  if (result === "layout/result.json") {
    for (const name of [
      "01-nested-images.png",
      "02-workspace-formula.png",
      "03-restored-layout.png",
    ])
      await cp(
        join("native-test-results/layout", name),
        join(release, "screenshots", name),
      );
  }
  if (result === "yazi-command/result.json") {
    for (const name of [
      "01-bundled-yazi-png.png",
      "02-bundled-yazi-jpeg.png",
      "03-yazi-tiled.png",
    ])
      await cp(
        join("native-test-results/yazi-command", name),
        join(release, "screenshots", name),
      );
  }
  if (result === "exit/result.json") {
    for (const name of ["01-before-exit.png", "02-after-exit.png"])
      await cp(
        join("native-test-results/exit", name),
        join(release, "screenshots", name),
      );
  }
  if (result === "nvim-command/result.json") {
    for (const name of ["01-command-formula.png", "02-command-image.png"])
      await cp(
        join("native-test-results/nvim-command", name),
        join(release, "screenshots", name),
      );
  }
  if (result === "compact/result.json") {
    for (const name of [
      "01-compact-single.png",
      "02-compact-images.png",
      "03-compact-nvim.png",
    ])
      await cp(
        join("native-test-results/compact", name),
        join(release, "screenshots", name),
      );
  }
}
await writeFile(
  join(evidence, "result.json"),
  JSON.stringify(
    {
      date: new Date().toISOString(),
      release,
      version: manifest.version,
      verifiedHashes: manifest.files,
      checks,
    },
    null,
    2,
  ),
);
console.log(
  "Portable acceptance passed with native tiling, workspaces, saved layouts, floating windows, bundled Neovim and ConPTY (no Zellij).",
);
