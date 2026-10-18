// Test the user's actual entry point: type `nvim`, not the example button.
import { chromium, expect } from "@playwright/test";
import { spawn, spawnSync } from "node:child_process";
import { mkdir, readFile, writeFile, cp } from "node:fs/promises";
import { dirname, resolve, join } from "node:path";
import { createHash, randomUUID } from "node:crypto";
const output = resolve("native-test-results/nvim-command"),
  run = join(output, randomUUID());
await mkdir(run, { recursive: true });
const appPath = resolve(
  process.env.LUMEN_APP || "src-tauri/target/release/lumen-terminal.exe",
);
const launcherPath = process.env.LUMEN_APP
  ? join(dirname(appPath), "bin/nvim.exe")
  : resolve("src-tauri/target/release/nvim.exe");
const runtimePath = process.env.LUMEN_APP
  ? join(dirname(appPath), "nvim/bin/nvim.exe")
  : resolve("../../work/nvim-runtime/nvim-win64/bin/nvim.exe");
const hash = async (path) =>
  createHash("sha256")
    .update(await readFile(path))
    .digest("hex");
const appHash = await hash(appPath),
  launcherHash = await hash(launcherPath);
const quote = (s) => "'" + s.replaceAll("'", "''") + "'";
const lua = (s) => JSON.stringify(s.replaceAll("\\", "/"));
const normalized = (s) => s.replaceAll("\\", "/").toLowerCase();
const env = {
  ...process.env,
  TERM_PROGRAM: "Lumen",
  ...(process.env.LUMEN_APP
    ? { LUMEN_NVIM: "Z:/must-not-use-host-nvim.exe" }
    : { LUMEN_NVIM: runtimePath }),
};
const originalPath = process.env.PATH;
const checks = [];
let app,
  browser,
  page,
  logs = "";
const alive = (pid) => {
  try {
    process.kill(pid, 0);
    return true;
  } catch {
    return false;
  }
};
async function file(path) {
  let value;
  await expect
    .poll(
      async () => {
        try {
          value = await readFile(path, "utf8");
          return !!value;
        } catch {
          return false;
        }
      },
      { timeout: 15000 },
    )
    .toBe(true);
  return value;
}
const layer = () => page.locator(".terminal-layer.focused:visible");
async function input(text) {
  await layer().locator(".xterm-helper-textarea").focus();
  await page.keyboard.insertText(text);
  await page.keyboard.press("Enter");
}
async function ex(text) {
  await page.keyboard.press("Escape");
  await input(":" + text);
}
async function snapshot(label) {
  const path = join(run, label + ".json");
  await ex(
    `lua vim.fn.writefile({vim.json.encode({pid=vim.fn.getpid(),program=vim.v.progpath,plugin=vim.fn.exists(':LumenToggle'),name=vim.api.nvim_buf_get_name(0),cwd=vim.fn.getcwd(),args=vim.fn.argv()})}, ${lua(path)})`,
  );
  return JSON.parse(await file(path));
}
async function shellState(label) {
  const path = join(run, label + ".json");
  await input(
    `Set-PSReadLineOption -HistorySaveStyle SaveNothing; [IO.File]::WriteAllText(${quote(path)}, (@{pid=$PID; command=(Get-Command nvim).Source} | ConvertTo-Json -Compress))`,
  );
  return JSON.parse(await file(path));
}
async function closeAll() {
  for (
    let i = 0;
    i < 8 && (await page.locator(".session-close").count());
    i++
  ) {
    await page.locator(".session-close").last().click();
    const confirm = page.getByRole("button", { name: "结束会话", exact: true });
    if (await confirm.isVisible()) await confirm.click();
  }
}
try {
  const notes = join(run, "中文 笔记 & 100%.md"),
    second = join(run, "第二个 文件.md");
  const content =
    "# Lumen command launch\n\n$$\nE = mc^2\n$$\n\n![Local image](plot.svg)\n";
  await writeFile(notes, content);
  await writeFile(second, "second file\n");
  await writeFile(
    join(run, "plot.svg"),
    '<svg xmlns="http://www.w3.org/2000/svg" width="400" height="100"><rect width="400" height="100" fill="#93d7b0"/><circle cx="200" cy="50" r="35" fill="#ed8459"/></svg>',
  );

  // A fake user profile belongs exclusively to this test, never the host's config.
  const config = join(run, "config");
  for (const name of ["nvim", "lumen-nvim"]) {
    await mkdir(join(config, name), { recursive: true });
    await writeFile(
      join(config, name, "init.lua"),
      "vim.g.lumen_host_init = true\n",
    );
  }
  const probe = join(run, "headless.json");
  const headless = spawnSync(
    launcherPath,
    [
      "--headless",
      notes,
      "-c",
      `lua vim.fn.writefile({vim.json.encode({host=vim.g.lumen_host_init or false,plugin=vim.fn.exists(':LumenToggle'),program=vim.v.progpath,runtime=vim.env.VIMRUNTIME,cwd=vim.fn.getcwd(),args=vim.fn.argv(),updatecount=vim.o.updatecount,shada=vim.o.shadafile})}, ${lua(probe)})`,
      "-c",
      "cquit 7",
    ],
    {
      cwd: run,
      env: {
        ...env,
        XDG_CONFIG_HOME: config,
        VIMRUNTIME: "Z:/invalid-host-runtime",
        VIMINIT: "lua vim.g.lumen_host_init = true",
        LUA_INIT: "error('must not execute')",
      },
      windowsHide: true,
      encoding: "utf8",
      timeout: 20000,
    },
  );
  expect(headless.error).toBeUndefined();
  expect(headless.status).toBe(7);
  const inspected = JSON.parse(await file(probe));
  expect(inspected.host).toBe(false);
  expect(inspected.plugin).toBe(2);
  expect(inspected.updatecount).toBe(0); // -n disables swap writes via updatecount, not swapfile.
  expect(inspected.shada).toBe("NONE");
  expect(normalized(inspected.program)).toBe(normalized(runtimePath));
  expect(normalized(inspected.cwd)).toBe(normalized(run));
  expect(
    inspected.args.map((name) => normalized(resolve(inspected.cwd, name))),
  ).toEqual([normalized(notes)]);
  expect(normalized(inspected.runtime)).toBe(
    normalized(resolve(dirname(runtimePath), "../share/nvim/runtime")),
  );
  expect(process.env.PATH).toBe(originalPath);
  checks.push(
    "Native launcher preserves Unicode/metacharacter filenames, cwd and exit code; isolates host config/runtime and loads the rich plugin",
  );

  // A real relocated portable runtime, with a nonexistent developer override.
  const relocated = join(run, "portable 中文 & space");
  await mkdir(join(relocated, "bin"), { recursive: true });
  await cp(launcherPath, join(relocated, "bin/nvim.exe"));
  await cp(resolve(dirname(runtimePath), ".."), join(relocated, "nvim"), {
    recursive: true,
  });
  await cp(
    process.env.LUMEN_APP
      ? join(dirname(appPath), "integrations")
      : resolve("integrations"),
    join(relocated, "integrations"),
    { recursive: true },
  );
  const relocatedProbe = join(run, "relocated.json");
  const moved = spawnSync(
    join(relocated, "bin/nvim.exe"),
    [
      "--headless",
      "-c",
      `lua vim.fn.writefile({vim.json.encode({plugin=vim.fn.exists(':LumenToggle'),program=vim.v.progpath})}, ${lua(relocatedProbe)})`,
      "-c",
      "qa!",
    ],
    {
      env: { ...env, LUMEN_NVIM: "Z:/invalid-override.exe" },
      windowsHide: true,
      encoding: "utf8",
      timeout: 20000,
    },
  );
  expect(moved.error).toBeUndefined();
  expect(moved.status).toBe(0);
  const relocatedState = JSON.parse(await file(relocatedProbe));
  expect(relocatedState.plugin).toBe(2);
  expect(normalized(relocatedState.program)).toBe(
    normalized(join(relocated, "nvim/bin/nvim.exe")),
  );
  const version = spawnSync(join(relocated, "bin/nvim.exe"), ["--version"], {
    env,
    windowsHide: true,
    encoding: "utf8",
    timeout: 10000,
  });
  expect(version.status).toBe(0);
  expect(version.stdout).toContain("NVIM v0.12.6");
  checks.push(
    "Relocating the bundled launcher/runtime/plugin into a Chinese, space and ampersand directory still loads the local plugin and supports nvim --version",
  );

  const incomplete = join(run, "incomplete portable 中文", "bin", "nvim.exe");
  await mkdir(dirname(incomplete), { recursive: true });
  await cp(launcherPath, incomplete);
  const missing = spawnSync(incomplete, ["--version"], {
    env: { ...env, PATH: dirname(runtimePath) + ";" + originalPath },
    encoding: "utf8",
    timeout: 10000,
    windowsHide: true,
  });
  expect(missing.status).toBe(1);
  expect(missing.stderr).toContain("缺失");
  expect(missing.stdout).not.toContain("NVIM");
  checks.push(
    "An incomplete portable install fails clearly instead of using an inherited host nvim or developer override",
  );

  app = spawn(appPath, [], {
    env: {
      ...env,
      WEBVIEW2_USER_DATA_FOLDER: join(run, "profile"),
      WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS:
        "--remote-debugging-port=9234 --remote-debugging-address=127.0.0.1",
    },
    windowsHide: true,
    stdio: ["ignore", "pipe", "pipe"],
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
      if ((await fetch("http://127.0.0.1:9234/json/version")).ok) break;
    } catch {}
    await new Promise((r) => setTimeout(r, 500));
  }
  browser = await chromium.connectOverCDP("http://127.0.0.1:9234");
  page = browser.contexts()[0].pages()[0];
  await fullUi(page);
  page.on("pageerror", (e) => {
    logs += `\nPAGE ERROR: ${e.message}`;
  });
  await expect(page.locator(".session-item .running")).toHaveCount(1, {
    timeout: 20000,
  });
  const shell = await shellState("powershell-before");
  expect(normalized(shell.command)).toBe(normalized(launcherPath));
  await input("nvim");
  const blank = await snapshot("blank");
  expect(blank.name).toBe("");
  expect(blank.plugin).toBe(2);
  expect(normalized(blank.program)).toBe(normalized(runtimePath));
  checks.push(
    "Typing bare nvim in real PowerShell opens bundled Neovim with an empty buffer and the plugin already active",
  );
  await ex(`lua vim.cmd.edit(vim.fn.fnameescape(${lua(notes)}))`);
  const math = () =>
    layer().locator(".terminal-rich-item.rich-math .katex").first();
  await expect(math()).toBeVisible({ timeout: 15000 });
  await expect(math().locator("annotation")).toHaveText("E = mc^2");
  await ex("4");
  await layer().locator(".xterm-helper-textarea").focus();
  await page.keyboard.type("cc");
  await page.keyboard.insertText("E = mc^3");
  await page.keyboard.press("Escape");
  await expect(math().locator("annotation")).toHaveText("E = mc^3");
  await page.keyboard.type("u");
  await expect(math().locator("annotation")).toHaveText("E = mc^2");
  await page.screenshot({ path: join(output, "01-command-formula.png") });
  checks.push(
    "Command-launched Neovim renders a real file's formula, updates after editing, and supports undo",
  );
  await page.keyboard.press("Control+Alt+f");
  await layer().getByRole("button", { name: "最大化窗口" }).click();
  expect((await snapshot("floating")).pid).toBe(blank.pid);
  await expect(math()).toBeVisible();
  await page.keyboard.press("Control+Alt+f");
  expect((await snapshot("docked")).pid).toBe(blank.pid);
  checks.push(
    "Floating/docking a command-launched editor preserves its actual Neovim PID and formula rendering",
  );
  await ex("normal! 7Gzt");
  const image = () => layer().locator(".terminal-rich-item.rich-image img");
  await expect(image()).toBeVisible({ timeout: 15000 });
  await expect.poll(() => image().evaluate((el) => el.naturalWidth)).toBe(400);
  await page.screenshot({ path: join(output, "02-command-image.png") });
  checks.push(
    "The automatically loaded plugin renders a local image after document scrolling",
  );
  await ex("qa!");
  await expect.poll(() => alive(blank.pid), { timeout: 15000 }).toBe(false);
  await expect(layer().locator(".terminal-rich-item")).toHaveCount(0);
  expect((await shellState("powershell-after")).pid).toBe(shell.pid);
  checks.push(
    "Quitting command-launched Neovim clears overlays and returns to the same live PowerShell process",
  );

  await input(`nvim ${quote(notes)} ${quote(second)}`);
  await expect(math()).toBeVisible({ timeout: 15000 });
  const opened = await snapshot("arguments");
  expect(
    opened.args.map((name) => normalized(resolve(opened.cwd, name))),
  ).toEqual([normalized(notes), normalized(second)]);
  expect(normalized(opened.name)).toBe(normalized(notes));
  await ex("qa!");
  await expect.poll(() => alive(opened.pid)).toBe(false);
  checks.push(
    "PowerShell nvim file arguments preserve spaces, Chinese text, ampersands, percent signs and multiple files",
  );

  await page.getByRole("button", { name: "新建终端", exact: true }).click();
  await page
    .locator(".profile-menu")
    .getByRole("button", { name: /Command Prompt/ })
    .click();
  await expect(page.locator(".session-item .running")).toHaveCount(2, {
    timeout: 15000,
  });
  await layer().getByRole("button", { name: "最大化窗口" }).click();
  const where = join(run, "cmd-where.txt");
  await input(`where nvim > "${where}"`);
  expect(normalized((await file(where)).trim().split(/\r?\n/)[0])).toBe(
    normalized(launcherPath),
  );
  await input(`nvim "${notes}"`);
  await expect(math()).toBeVisible({ timeout: 15000 });
  const cmdEditor = await snapshot("cmd-editor");
  expect(cmdEditor.plugin).toBe(2);
  expect(normalized(cmdEditor.name)).toBe(normalized(notes));
  await ex("normal! 7Gzt");
  await expect(image()).toBeVisible({ timeout: 15000 });
  await ex("qa!");
  await expect.poll(() => alive(cmdEditor.pid)).toBe(false);
  await expect(layer().locator(".terminal-rich-item")).toHaveCount(0);
  const returned = join(run, "cmd-returned.txt");
  await input(`echo CMD_RETURNED> "${returned}"`);
  expect((await file(returned)).trim()).toBe("CMD_RETURNED");
  checks.push(
    "CMD resolves the same bundled launcher, renders formulas/images and returns to the Shell with no overlays",
  );
  await input(`nvim "${notes}"`);
  await expect(math()).toBeVisible({ timeout: 15000 });
  const closed = await snapshot("closed-editor");
  await layer().getByRole("button", { name: "关闭窗口", exact: true }).click();
  await page.getByRole("button", { name: "结束会话", exact: true }).click();
  await expect.poll(() => alive(closed.pid), { timeout: 15000 }).toBe(false);
  await expect(page.locator(".terminal-rich-item")).toHaveCount(0);
  expect(alive(shell.pid)).toBe(true);
  expect(await readFile(notes, "utf8")).toBe(content);
  checks.push(
    "Closing a pane kills its command-launched Neovim descendant and clears graphics without affecting another Shell or modifying the document",
  );
  if (/PAGE ERROR:/.test(logs)) throw new Error(logs);
  await writeFile(
    join(output, "result.json"),
    JSON.stringify(
      {
        date: new Date().toISOString(),
        appPath,
        appHash,
        launcherPath,
        launcherHash,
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
  if (page) await closeAll().catch(() => {});
  app?.kill();
  if (browser) await browser.close().catch(() => {});
}
import { fullUi } from "./full-ui.mjs";
