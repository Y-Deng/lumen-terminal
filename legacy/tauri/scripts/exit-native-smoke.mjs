// Exercise real Shell exit events, not a synthetic frontend close action.
import { chromium, expect } from "@playwright/test";
import { spawn } from "node:child_process";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import { join, resolve } from "node:path";
import { createHash, randomUUID } from "node:crypto";
const output = resolve("native-test-results/exit");
const run = join(output, randomUUID());
await mkdir(run, { recursive: true });
const appPath = resolve(
  process.env.LUMEN_APP || "src-tauri/target/release/lumen-terminal.exe",
);
const appHash = createHash("sha256")
  .update(await readFile(appPath))
  .digest("hex");
const checks = [],
  pids = [];
let browser,
  page,
  logs = "",
  launchError;
const app = spawn(appPath, [], {
  windowsHide: true,
  stdio: ["ignore", "pipe", "pipe"],
  env: {
    ...process.env,
    WEBVIEW2_USER_DATA_FOLDER: join(run, "profile"),
    WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS:
      "--remote-debugging-port=9236 --remote-debugging-address=127.0.0.1",
  },
});
app.on("error", (e) => {
  launchError = e;
});
app.stdout.on("data", (d) => {
  logs += d;
});
app.stderr.on("data", (d) => {
  logs += d;
});
const quote = (s) => "'" + s.replaceAll("'", "''") + "'";
const pane = (id) => page.locator(`[data-pane-id="${id}"]`);
const focused = () => page.locator(".terminal-layer.focused:visible");
const focusedId = () => focused().getAttribute("data-pane-id");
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
        value = await readFile(path, "utf8").catch(() => "");
        return !!value;
      },
      { timeout: 20000 },
    )
    .toBe(true);
  return value;
}
async function chord(prefix, key) {
  await page.keyboard.press(`Control+${prefix}`);
  await page.keyboard.press(key);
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
    `Set-PSReadLineOption -HistorySaveStyle SaveNothing; [IO.File]::WriteAllText(${quote(path)}, (@{pid=$PID; rows=[Console]::WindowHeight; cols=[Console]::WindowWidth} | ConvertTo-Json -Compress))`,
  );
  const value = JSON.parse(await file(path));
  pids.push(value.pid);
  return value;
}
async function gone(id, pid) {
  await expect(pane(id)).toHaveCount(0, { timeout: 15000 });
  await expect.poll(() => alive(pid), { timeout: 15000 }).toBe(false);
}
async function screen(id, label) {
  const path = join(run, randomUUID() + ".txt");
  await shell(
    id,
    `Clear-Host; Write-Host ${quote(label)} -ForegroundColor Green; [IO.File]::WriteAllText(${quote(path)}, 'ready')`,
  );
  await file(path);
  await page.waitForTimeout(150);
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
  for (let i = 0; i < 80; i++) {
    if (launchError) throw launchError;
    if (app.exitCode !== null) throw new Error(logs);
    try {
      if ((await fetch("http://127.0.0.1:9236/json/version")).ok) break;
    } catch {}
    await new Promise((r) => setTimeout(r, 500));
  }
  browser = await chromium.connectOverCDP("http://127.0.0.1:9236");
  page = browser.contexts()[0].pages()[0];
  page.on("pageerror", (e) => {
    logs += `\nPAGE ERROR: ${e.message}`;
  });
  await expect(page.locator(".session-item .running")).toHaveCount(1, {
    timeout: 20000,
  });
  const a = await focusedId(),
    sa = await state(a);
  const aDom = await pane(a).locator(".xterm").elementHandle();
  // Match the user's top + bottom-left + bottom-right layout.
  await chord("p", "d");
  await expect(page.locator(".session-item .running")).toHaveCount(2, {
    timeout: 20000,
  });
  const b = await focusedId(),
    sb = await state(b);
  const bDom = await pane(b).locator(".xterm").elementHandle();
  await chord("p", "r");
  await expect(page.locator(".session-item .running")).toHaveCount(3, {
    timeout: 20000,
  });
  const c = await focusedId(),
    sc = await state(c);
  const before = await pane(b).boundingBox();
  await screen(a, "Top pane - original Shell stays running");
  await screen(b, "Bottom-left pane - will expand when its sibling exits");
  await screen(c, "Bottom-right pane - exit closes this pane automatically");
  await page.screenshot({ path: join(output, "01-before-exit.png") });
  await shell(c, "exit");
  await gone(c, sc.pid);
  await expect(
    page.getByRole("separator", { name: "调整左右分屏" }),
  ).toHaveCount(0);
  await expect(pane(b).locator(".xterm-helper-textarea")).toBeFocused();
  expect((await pane(b).boundingBox()).width).toBeGreaterThan(
    before.width * 1.8,
  );
  expect((await state(b)).pid).toBe(sb.pid);
  expect(await bDom.evaluate((el) => el.isConnected)).toBe(true);
  expect(await aDom.evaluate((el) => el.isConnected)).toBe(true);
  await screen(
    b,
    "Sibling exited - this pane expanded; same Shell process, no restart",
  );
  await page.screenshot({ path: join(output, "02-after-exit.png") });
  checks.push(
    "PowerShell exit removes bottom-right pane, collapses nested split, focuses surviving sibling without remount/restart",
  );

  await shell(b, "exit");
  await gone(b, sb.pid);
  await expect(page.locator(".tile-divider")).toHaveCount(0);
  await expect(pane(a).locator(".xterm-helper-textarea")).toBeFocused();
  await expect.poll(async () => (await state(a)).rows).toBeGreaterThan(sb.rows);
  expect((await state(a)).pid).toBe(sa.pid);
  checks.push(
    "Second exit collapses remaining split and restores full-size original Shell",
  );

  await page.keyboard.press("Alt+f");
  await expect(page.locator(".session-item .running")).toHaveCount(2, {
    timeout: 20000,
  });
  const d = await focusedId(),
    sd = await state(d);
  await expect(pane(d)).toHaveClass(/floating-window/);
  await shell(d, "exit");
  await gone(d, sd.pid);
  await expect(pane(a).locator(".xterm-helper-textarea")).toBeFocused();
  checks.push(
    "Successful floating Shell exit removes the entire floating window and restores tile focus",
  );

  await page.keyboard.press("Alt+f");
  await expect(page.locator(".session-item .running")).toHaveCount(2, {
    timeout: 20000,
  });
  const errorPane = await focusedId(),
    se = await state(errorPane);
  await shell(errorPane, "exit 7");
  await expect(page.locator(".session-item .exited")).toHaveCount(1, {
    timeout: 15000,
  });
  await expect(pane(errorPane)).toBeVisible();
  await expect.poll(() => alive(se.pid)).toBe(false);
  await chord("p", "x");
  await page.keyboard.press("Enter");
  await expect(pane(errorPane)).toHaveCount(0);
  checks.push(
    "Nonzero exit preserves a diagnostic pane which remains dismissible with the close shortcut",
  );

  await chord("t", "n");
  await expect(page.locator(".session-item .running")).toHaveCount(2, {
    timeout: 20000,
  });
  const hidden = await focusedId(),
    sh = await state(hidden);
  const armed = join(run, "hidden-armed.txt");
  await shell(
    hidden,
    `[IO.File]::WriteAllText(${quote(armed)}, 'ready'); Start-Sleep -Seconds 3; exit 0`,
  );
  await file(armed);
  await chord("t", "1");
  await page.keyboard.press("Escape");
  await gone(hidden, sh.pid);
  expect(await focusedId()).toBe(a);
  await expect(pane(a).locator(".xterm-helper-textarea")).toBeFocused();
  await expect(page.getByRole("tab").first()).toHaveAttribute(
    "aria-selected",
    "true",
  );
  expect((await state(a)).pid).toBe(sa.pid);
  checks.push(
    "Background workspace exit removes only its own pane and never switches or steals focus from the active workspace",
  );

  // An unrelated natural exit must not dismiss another pane's confirmation.
  await chord("p", "r");
  await expect(page.locator(".session-item .running")).toHaveCount(2, {
    timeout: 20000,
  });
  const delayed = await focusedId(),
    sx = await state(delayed);
  const waiting = join(run, "delayed-armed.txt");
  await shell(
    delayed,
    `[IO.File]::WriteAllText(${quote(waiting)}, 'ready'); Start-Sleep -Seconds 3; exit 0`,
  );
  await file(waiting);
  await pane(a).locator(".xterm-helper-textarea").focus();
  await chord("p", "x");
  await expect(
    page.getByRole("dialog", { name: "关闭终端确认" }),
  ).toBeVisible();
  await gone(delayed, sx.pid);
  await expect(
    page.getByRole("dialog", { name: "关闭终端确认" }),
  ).toBeVisible();
  await page.keyboard.press("Escape");
  expect((await state(a)).pid).toBe(sa.pid);
  checks.push(
    "An unrelated Shell exit preserves the other pane's close confirmation and cancellation keeps that Shell alive",
  );

  await shell(a, "exit");
  await gone(a, sa.pid);
  await expect(
    page.locator(
      ".terminal-layer, .terminal-rich-item, .lumen-kitty-layer, .xterm-image-layer-top",
    ),
  ).toHaveCount(0);
  await expect(
    page.getByRole("heading", { name: "开启一个新会话" }),
  ).toBeVisible();
  expect(app.exitCode).toBe(null);
  checks.push(
    "Last Shell exit leaves a usable empty workspace, no residual terminal/media nodes and a running application",
  );

  await page.keyboard.press("Alt+n");
  await expect(page.locator(".session-item .running")).toHaveCount(1, {
    timeout: 20000,
  });
  const last = await focusedId(),
    sl = await state(last);
  await shell(last, "exit");
  await gone(last, sl.pid);
  await expect(page.locator(".session-item")).toHaveCount(0);
  checks.push(
    "Alt N creates a working Shell after the last pane exited; the replacement also closes automatically",
  );

  for (const pid of new Set(pids))
    await expect.poll(() => alive(pid)).toBe(false);
  if (/PAGE ERROR:/.test(logs)) throw new Error(logs);
  await writeFile(
    join(output, "result.json"),
    JSON.stringify(
      {
        date: new Date().toISOString(),
        appPath,
        appHash,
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
  if (page && app.exitCode === null) await closeAll().catch(() => {});
  app.kill();
  if (browser) await browser.close().catch(() => {});
}
