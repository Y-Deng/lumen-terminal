import { execFileSync, spawnSync } from "node:child_process";
import { mkdir, readdir, writeFile } from "node:fs/promises";
import { resolve, join } from "node:path";
const source = resolve(
  process.argv[2] || "../../work/zellij-0.45.1/source/zellij-0.45.1",
);
const pristine = resolve(
  process.argv[3] || "../../work/zellij-patch-check/zellij-0.45.1",
);
const deps = join(source, "target/release/deps");
const output = resolve("native-test-results/zellij-kitty-store");
await mkdir(output, { recursive: true });
const matches = (await readdir(deps)).filter(
  (f) => f.startsWith("libbase64-") && f.endsWith(".rlib"),
);
if (matches.length !== 1) throw new Error(`Ambiguous base64: ${matches}`);
const rustc = execFileSync(
  "rustup",
  ["which", "--toolchain", "1.95.0", "rustc"],
  { encoding: "utf8", windowsHide: true },
).trim();
const results = [];
for (const [name, root] of [
  ["patched", source],
  ["official-baseline", pristine],
]) {
  const exe = join(output, `${name}.exe`);
  execFileSync(
    rustc,
    [
      "--test",
      "--edition=2021",
      "-C",
      "lto",
      ...(name === "patched" ? ["--cfg", "patched"] : []),
      "compat/kitty-store-regression.rs",
      "-L",
      `dependency=${deps}`,
      "--extern",
      `base64=${join(deps, matches[0])}`,
      "-o",
      exe,
    ],
    {
      env: {
        ...process.env,
        LUMEN_ZELLIJ_KITTY_STORE_SOURCE: join(
          root,
          "zellij-server/src/panes/kitty_graphics/store.rs",
        ),
      },
      stdio: "inherit",
      windowsHide: true,
    },
  );
  const result = spawnSync(exe, [], { encoding: "utf8", windowsHide: true });
  results.push({
    name,
    status: result.status,
    stdout: result.stdout,
    stderr: result.stderr,
  });
}
await writeFile(join(output, "result.json"), JSON.stringify(results, null, 2));
console.log(JSON.stringify(results, null, 2));
if (results[0].status !== 0 || results[1].status !== 101)
  throw new Error("Unexpected A/B regression result");
