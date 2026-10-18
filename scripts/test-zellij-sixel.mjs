import { execFileSync, spawnSync } from "node:child_process";
import { mkdir, readdir, writeFile } from "node:fs/promises";
import { resolve, join } from "node:path";
const source = resolve(
  process.argv[2] || "../../work/zellij-0.45.1/source/zellij-0.45.1",
);
const pristine = resolve(
  process.argv[3] || "../../work/zellij-patch-check/zellij-0.45.1",
);
const deps = join(source, "target/release/deps"),
  output = resolve("native-test-results/zellij-sixel");
await mkdir(output, { recursive: true });
const files = await readdir(deps);
const externs = ["sixel_image", "sixel_tokenizer"].flatMap((name) => {
  const matches = files.filter(
    (f) => f.startsWith(`lib${name}-`) && f.endsWith(".rlib"),
  );
  if (matches.length !== 1) throw new Error(`Ambiguous ${name}: ${matches}`);
  return ["--extern", `${name}=${join(deps, matches[0])}`];
});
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
      "compat/sixel-regression.rs",
      "-L",
      `dependency=${deps}`,
      ...externs,
      "-o",
      exe,
    ],
    {
      env: {
        ...process.env,
        LUMEN_ZELLIJ_SIXEL_SOURCE: join(
          root,
          "zellij-server/src/panes/sixel.rs",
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
