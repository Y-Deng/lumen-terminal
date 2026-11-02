// User entry point: type yazi in the actual bundled PowerShell/CMD terminal.
import { chromium, expect } from "@playwright/test";
import { spawn, spawnSync } from "node:child_process";
import { cp, mkdir, readFile, readdir, writeFile } from "node:fs/promises";
import { dirname, join, resolve } from "node:path";
import { createHash, randomUUID } from "node:crypto";
const output = resolve("native-test-results/yazi-command"),
  run = join(output, randomUUID());
await mkdir(run, { recursive: true });
const appPath = resolve(
  process.env.LUMEN_APP || "src-tauri/target/release/lumen-terminal.exe",
);
const root = process.env.LUMEN_APP ? dirname(appPath) : resolve(".");
const launcherPath = process.env.LUMEN_APP
  ? join(root, "bin/yazi.exe")
  : resolve("src-tauri/target/release/yazi.exe");
const runtime = join(root, process.env.LUMEN_APP ? "yazi" : "runtime/yazi");
const plugin = join(
  root,
  process.env.LUMEN_APP
    ? "integrations/yazi/plugins/mime-ext.yazi"
    : "runtime/yazi-mime",
);
const hash = async (path) =>
  createHash("sha256")
    .update(await readFile(path))
    .digest("hex");
const appHash = await hash(appPath),
  launcherHash = await hash(launcherPath),
  runtimeHash = await hash(join(runtime, "yazi.exe"));
const quote = (s) => "'" + s.replaceAll("'", "''") + "'";
const normalize = (s) => s.replaceAll("\\", "/").toLowerCase();
const temp = join(run, "temp"),
  host = join(run, "host-config"),
  photos = join(run, "中文 照片 & 100%");
for (const path of [temp, host, photos]) await mkdir(path, { recursive: true });
const hostInit = "error('HOST YAZI CONFIG MUST NOT LOAD')\n";
await writeFile(join(host, "init.lua"), hostInit);
await writeFile(join(host, "yazi.toml"), "invalid = [\n");
const env = {
  ...process.env,
  TEMP: temp,
  TMP: temp,
  YAZI_CONFIG_HOME: host,
  YAZI_FILE_ONE: "Z:/missing-file.exe",
  LUMEN_YAZI: "Z:/must-not-use-host-yazi.exe",
};
const checks = [];
let app,
  browser,
  page,
  logs = "";
const pane = (id) => page.locator(`[data-pane-id="${id}"]`);
const focused = () => page.locator(".terminal-layer.focused:visible");
const focusedId = () => focused().getAttribute("data-pane-id");
async function file(path) {
  let value;
  await expect
    .poll(
      async () => {
        value = await readFile(path, "utf8").catch(() => "");
        return !!value;
      },
      { timeout: 20000 },
    )
    .toBe(true);
  return value;
}
async function shell(id, text) {
  await pane(id).locator(".xterm-helper-textarea").focus();
  await page.keyboard.insertText(text);
  await page.keyboard.press("Enter");
}
async function state(id) {
  const path = join(run, randomUUID() + ".json");
  await shell(
    id,
    `Set-PSReadLineOption -HistorySaveStyle SaveNothing; $env:TEMP=${quote(temp)}; $env:TMP=${quote(temp)}; [IO.File]::WriteAllText(${quote(path)}, (@{pid=$PID; command=(Get-Command yazi).Source; config=$env:YAZI_CONFIG_HOME; cwd=(Get-Location).Path} | ConvertTo-Json -Compress))`,
  );
  return JSON.parse(await file(path));
}
const graphicsSelector =
  ".lumen-kitty-layer, .lumen-kitty-underlay, .xterm-image-layer-top";
async function pixels(id) {
  return pane(id)
    .locator(graphicsSelector)
    .evaluateAll((nodes) => {
      const sum = { colored: 0, red: 0, green: 0, blue: 0 };
      for (const c of nodes) {
        if (!c.width || !c.height) continue;
        const data = c
          .getContext("2d")
          ?.getImageData(0, 0, c.width, c.height).data;
        if (!data) continue;
        for (let i = 0; i < data.length; i += 4) {
          const [r, g, b, a] = data.slice(i, i + 4);
          if (a < 100 || Math.max(r, g, b) - Math.min(r, g, b) < 50) continue;
          sum.colored++;
          if (r > g + 50 && r > b + 50) sum.red++;
          if (g > r + 50 && g > b + 50) sum.green++;
          if (b > r + 50 && b > g + 50) sum.blue++;
        }
      }
      return sum;
    });
}
async function color(id, name) {
  await expect
    .poll(async () => (await pixels(id))[name], { timeout: 20000 })
    .toBeGreaterThan(500);
}
async function profiles() {
  return (await readdir(temp)).filter((s) => s.startsWith("lumen-yazi-"));
}
async function quit(id, done) {
  await pane(id).locator(".xterm-helper-textarea").focus();
  await page.keyboard.press("q");
  await file(done);
  await expect.poll(async () => (await pixels(id)).colored).toBe(0);
  await expect.poll(profiles).toEqual([]);
}
async function chord(prefix, key) {
  await page.keyboard.press(`Control+${prefix}`);
  await page.keyboard.press(key);
}
async function closeAll() {
  await page.keyboard.press("Escape");
  for (
    let i = 0;
    i < 8 && (await page.locator(".terminal-layer").count());
    i++
  ) {
    await page.getByRole("tab").first().click();
    await chord("t", "x");
    if (await page.getByRole("dialog").count())
      await page.keyboard.press("Enter");
    await expect(page.getByRole("dialog")).toHaveCount(0);
  }
}
try {
  const version = spawnSync(launcherPath, ["--version"], {
    env,
    cwd: photos,
    windowsHide: true,
    encoding: "utf8",
    timeout: 20000,
  });
  expect(version.error).toBeUndefined();
  expect(version.status).toBe(0);
  expect(version.stdout).toContain("26.9.1");
  await expect.poll(profiles).toEqual([]);
  checks.push(
    "Native yazi shim launches pinned 26.9.1 despite hostile host overrides and removes its private profile on return",
  );

  const relocated = join(run, "便携 程序 & 100%");
  await mkdir(join(relocated, "bin"), { recursive: true });
  await cp(launcherPath, join(relocated, "bin/yazi.exe"));
  await cp(runtime, join(relocated, "yazi"), { recursive: true });
  await cp(
    join(root, "integrations/yazi"),
    join(relocated, "integrations/yazi"),
    { recursive: true },
  );
  await cp(plugin, join(relocated, "integrations/yazi/plugins/mime-ext.yazi"), {
    recursive: true,
  });
  const moved = spawnSync(join(relocated, "bin/yazi.exe"), ["--version"], {
    env,
    cwd: photos,
    windowsHide: true,
    encoding: "utf8",
    timeout: 20000,
  });
  expect(moved.status).toBe(0);
  expect(moved.stdout).toContain("26.9.1");
  const bad = spawnSync(
    join(relocated, "bin/yazi.exe"),
    ["--lumen-invalid-option"],
    { env, windowsHide: true, encoding: "utf8", timeout: 20000 },
  );
  expect(bad.status).toBe(2);
  checks.push(
    "Relocated Chinese/space/metacharacter portable path works and Yazi's nonzero exit code is preserved",
  );

  const incomplete = join(run, "incomplete/bin");
  await mkdir(incomplete, { recursive: true });
  await cp(launcherPath, join(incomplete, "yazi.exe"));
  const missing = spawnSync(join(incomplete, "yazi.exe"), ["--version"], {
    env,
    windowsHide: true,
    encoding: "utf8",
    timeout: 20000,
  });
  expect(missing.status).toBe(1);
  expect(missing.stderr).toContain("Yazi");
  expect(missing.stdout).not.toContain("26.9.1");
  checks.push(
    "Incomplete bundle fails explicitly instead of silently falling back to a host Yazi",
  );

  app = spawn(appPath, [], {
    windowsHide: true,
    stdio: ["ignore", "pipe", "pipe"],
    env: {
      ...env,
      WEBVIEW2_USER_DATA_FOLDER: join(run, "profile"),
      WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS:
        "--remote-debugging-port=9237 --remote-debugging-address=127.0.0.1",
    },
  });
  let launchError;
  app.on("error", (e) => {
    launchError = e;
  });
  app.stdout.on("data", (d) => {
    logs += d;
  });
  app.stderr.on("data", (d) => {
    logs += d;
  });
  for (let i = 0; i < 80; i++) {
    if (launchError) throw launchError;
    if (app.exitCode !== null) throw new Error(logs);
    try {
      if ((await fetch("http://127.0.0.1:9237/json/version")).ok) break;
    } catch {}
    await new Promise((r) => setTimeout(r, 500));
  }
  browser = await chromium.connectOverCDP("http://127.0.0.1:9237");
  page = browser.contexts()[0].pages()[0];
  page.on("pageerror", (e) => {
    logs += `\nPAGE ERROR: ${e.message}`;
  });
  await expect(page.locator(".session-item .running")).toHaveCount(1, {
    timeout: 20000,
  });
  const a = await focusedId(),
    original = await state(a);
  expect(normalize(original.command)).toBe(normalize(launcherPath));
  expect(original.config).toBe(host);
  for (const [name, mime, fill] of [
    ["01-red.png", "image/png", "#ee3030"],
    ["02-green.jpg", "image/jpeg", "#30ee30"],
    ["03-blue.webp", "image/webp", "#3030ee"],
  ]) {
    const png = await page.evaluate(
      ({ mime, fill }) => {
        const canvas = document.createElement("canvas");
        canvas.width = 480;
        canvas.height = 300;
        const ctx = canvas.getContext("2d");
        ctx.fillStyle = fill;
        ctx.fillRect(0, 0, 480, 300);
        ctx.fillStyle = "white";
        ctx.font = "24px sans-serif";
        ctx.fillText("Lumen bundled Yazi", 45, 155);
        return canvas.toDataURL(mime).split(",")[1];
      },
      { mime, fill },
    );
    await writeFile(join(photos, name), Buffer.from(png, "base64"));
  }
  await writeFile(
    join(photos, "04-text.txt"),
    "Text selection: image should disappear.\n",
  );
  await shell(a, `Set-Location -LiteralPath ${quote(photos)}`);
  const done = join(run, "bare-done.txt");
  await shell(a, `yazi; [IO.File]::WriteAllText(${quote(done)}, 'done')`);
  await color(a, "red");
  await expect.poll(profiles).toHaveLength(1);
  const generated = join(temp, (await profiles())[0]);
  expect(await readFile(join(generated, "init.lua"), "utf8")).not.toContain(
    "HOST YAZI",
  );
  expect(await readFile(join(generated, "yazi.toml"), "utf8")).toContain(
    "mime-ext.local",
  );
  await page.screenshot({ path: join(output, "01-bundled-yazi-png.png") });
  checks.push(
    "Typing bare yazi in PowerShell opens the current folder and auto-previews PNG using isolated shipped config, without file.exe setup",
  );

  await page.keyboard.press("j");
  await color(a, "green");
  await page.screenshot({ path: join(output, "02-bundled-yazi-jpeg.png") });
  await page.keyboard.press("j");
  await color(a, "blue");
  checks.push(
    "Selecting JPEG and WebP with j updates real colored preview pixels automatically",
  );
  await page.keyboard.press("j");
  await expect.poll(async () => (await pixels(a)).colored).toBe(0);
  await page.keyboard.press("k");
  await color(a, "blue");
  await quit(a, done);
  expect((await state(a)).pid).toBe(original.pid);
  expect((await state(a)).config).toBe(host);
  expect(await readFile(join(host, "init.lua"), "utf8")).toBe(hostInit);
  checks.push(
    "Text selection clears images; q removes previews/private cache and returns to the same Shell without altering host Yazi config",
  );

  const folders = join(run, "目录导航"),
    inner = join(folders, "子文件夹 & 中文");
  await mkdir(inner, { recursive: true });
  await cp(join(photos, "01-red.png"), join(inner, "photo.png"));
  const cwdFile = join(run, "cwd.txt"),
    navDone = join(run, "nav-done.txt");
  await shell(
    a,
    `yazi ${quote(folders)} --cwd-file ${quote(cwdFile)}; [IO.File]::WriteAllText(${quote(navDone)}, 'done')`,
  );
  await expect.poll(profiles).toHaveLength(1);
  await page.waitForTimeout(500);
  await page.keyboard.press("l");
  await color(a, "red");
  await page.keyboard.press("h");
  await expect.poll(async () => (await pixels(a)).colored).toBe(0);
  await page.keyboard.press("l");
  await color(a, "red");
  await quit(a, navDone);
  expect(normalize((await file(cwdFile)).trim())).toBe(normalize(inner));
  checks.push(
    "Quoted Chinese/metacharacter folder arguments and h/l directory navigation work, with correct cwd-file on exit",
  );

  const floatingDone = join(run, "floating-done.txt");
  await shell(
    a,
    `yazi ${quote(join(photos, "02-green.jpg"))}; [IO.File]::WriteAllText(${quote(floatingDone)}, 'done')`,
  );
  await color(a, "green");
  const dom = await pane(a).locator(".xterm").elementHandle();
  await chord("p", "r");
  await expect(page.locator(".session-item .running")).toHaveCount(2, {
    timeout: 20000,
  });
  const b = await focusedId(),
    sibling = await state(b);
  await color(a, "green");
  await pane(a).locator(".xterm-helper-textarea").focus();
  await chord("p", "e");
  await color(a, "green");
  await chord("n", "l");
  await page.keyboard.press("Escape");
  await color(a, "green");
  await chord("p", "e");
  await color(a, "green");
  expect(await dom.evaluate((el) => el.isConnected)).toBe(true);
  await page.screenshot({ path: join(output, "03-yazi-tiled.png") });
  await quit(a, floatingDone);
  expect((await state(a)).pid).toBe(original.pid);
  expect((await state(b)).pid).toBe(sibling.pid);
  checks.push(
    "Yazi preview survives split, float, resize and dock in the same xterm; quitting leaves both original Shell processes alive",
  );

  await page.keyboard.press("Control+Shift+h");
  await page.getByRole("button", { name: "新建终端", exact: true }).click();
  await page
    .locator(".profile-menu")
    .getByRole("button", { name: /Command Prompt/ })
    .click();
  await expect(page.locator(".session-item .running")).toHaveCount(3, {
    timeout: 20000,
  });
  const c = await focusedId(),
    cmdDone = join(run, "cmd-done.txt");
  await shell(
    c,
    `set "TEMP=${temp}" & set "TMP=${temp}" & yazi "${join(photos, "01-red.png")}" & echo done>"${cmdDone}"`,
  );
  await color(c, "red");
  await quit(c, cmdDone);
  await expect(page.locator(".session-item .running")).toHaveCount(3);
  checks.push(
    "Bare yazi also resolves in CMD, previews a quoted image path and exits back to its live Shell",
  );

  await shell(a, `yazi ${quote(join(photos, "03-blue.webp"))}`);
  await color(a, "blue");
  await chord("p", "x");
  await page.keyboard.press("Enter");
  await expect(pane(a)).toHaveCount(0);
  expect((await state(b)).pid).toBe(sibling.pid);
  await closeAll();
  await expect(
    page.locator(
      ".terminal-layer, .terminal-rich-item, .lumen-kitty-layer, .xterm-image-layer-top",
    ),
  ).toHaveCount(0);
  checks.push(
    "Closing a pane with Yazi active removes its preview and leaves the sibling Shell alive; closing all workspaces removes every media node",
  );
  if (/PAGE ERROR:/.test(logs)) throw new Error(logs);
  await writeFile(
    join(output, "result.json"),
    JSON.stringify(
      {
        date: new Date().toISOString(),
        appPath,
        appHash,
        launcherHash,
        runtimeHash,
        passed: checks,
        logs,
      },
      null,
      2,
    ),
  );
  console.log(JSON.stringify({ passed: checks }, null, 2));
} catch (error) {
  if (page)
    await page
      .screenshot({ path: join(output, "failure.png") })
      .catch(() => {});
  await writeFile(
    join(output, "failure.log"),
    `${error}\n${logs}\nPassed: ${checks.join("; ")}`,
  );
  throw error;
} finally {
  if (page && app?.exitCode === null) await closeAll().catch(() => {});
  app?.kill();
  if (browser) await browser.close().catch(() => {});
}
