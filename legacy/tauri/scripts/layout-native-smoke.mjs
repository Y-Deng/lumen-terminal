// Native Windows regression: actual Shell/TUI processes, never a Zellij wrapper.
import { chromium, expect } from "@playwright/test";
import { spawn } from "node:child_process";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import { dirname, resolve } from "node:path";
import { createHash, randomUUID } from "node:crypto";
const output = resolve("native-test-results/layout"),
  run = resolve(output, randomUUID());
await mkdir(run, { recursive: true });
const appPath = resolve(
  process.env.LUMEN_APP || "src-tauri/target/release/lumen-terminal.exe",
);
const appHash = createHash("sha256")
  .update(await readFile(appPath))
  .digest("hex");
const cli = resolve(dirname(appPath), "lumen-cli.exe"),
  checks = [];
let app,
  browser,
  page,
  logs = "";
const quote = (s) => "'" + s.replaceAll("'", "''") + "'";
const alive = (pid) => {
  try {
    process.kill(pid, 0);
    return true;
  } catch {
    return false;
  }
};
async function launch() {
  let launchError;
  app = spawn(appPath, [], {
    windowsHide: true,
    stdio: ["ignore", "pipe", "pipe"],
    env: {
      ...process.env,
      ...(!process.env.LUMEN_APP
        ? {
            LUMEN_NVIM: resolve(
              "../../work/nvim-runtime/nvim-win64/bin/nvim.exe",
            ),
          }
        : {}),
      WEBVIEW2_USER_DATA_FOLDER: resolve(run, "profile"),
      WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS:
        "--remote-debugging-port=9233 --remote-debugging-address=127.0.0.1",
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
  for (let i = 0; i < 80; i++) {
    if (launchError) throw launchError;
    if (app.exitCode !== null) throw new Error(logs);
    try {
      if ((await fetch("http://127.0.0.1:9233/json/version")).ok) break;
    } catch {}
    await new Promise((r) => setTimeout(r, 500));
  }
  browser = await chromium.connectOverCDP("http://127.0.0.1:9233");
  page = browser.contexts()[0].pages()[0];
  await fullUi(page);
  page.on("pageerror", (e) => {
    logs += `\nPAGE ERROR: ${e.message}`;
  });
}
const pane = (id) => page.locator(`[data-pane-id="${id}"]`);
const focusedId = () =>
  page.locator(".terminal-layer.focused:visible").getAttribute("data-pane-id");
async function shell(id, text) {
  await pane(id).locator(".xterm-helper-textarea").focus();
  await page.keyboard.insertText(text);
  await page.keyboard.press("Enter");
}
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
      { timeout: 20000 },
    )
    .toBe(true);
  return value;
}
async function state(id, label, token) {
  const path = resolve(run, `${label}.json`);
  await shell(
    id,
    `${token ? `Set-PSReadLineOption -HistorySaveStyle SaveNothing; $lumenToken=${quote(token)};` : ""} [IO.File]::WriteAllText(${quote(path)}, (@{pid=$PID; started=[Diagnostics.Process]::GetCurrentProcess().StartTime.ToUniversalTime().Ticks.ToString(); token=$lumenToken; columns=[Console]::WindowWidth; rows=[Console]::WindowHeight} | ConvertTo-Json -Compress))`,
  );
  return JSON.parse(await file(path));
}
async function ink(id, selector) {
  return pane(id)
    .locator(selector)
    .evaluateAll((nodes) =>
      nodes.reduce((count, c) => {
        if (!c.width || !c.height) return count;
        const data = c
          .getContext("2d")
          ?.getImageData(0, 0, c.width, c.height).data;
        if (data)
          for (let i = 0; i < data.length; i += 4)
            if (
              data[i + 3] > 100 &&
              Math.max(data[i], data[i + 1], data[i + 2]) -
                Math.min(data[i], data[i + 1], data[i + 2]) >
                40
            )
              count++;
        return count;
      }, 0),
    );
}
async function closeAll() {
  while (await page.locator(".session-item").count()) {
    const count = await page.locator(".session-item").count();
    await page
      .locator(".session-item")
      .first()
      .locator("button")
      .first()
      .click();
    await page
      .locator(".workspace-tab.selected")
      .getByRole("button", { name: /关闭工作区/ })
      .click();
    await page
      .getByRole("button", { name: "关闭工作区并结束会话", exact: true })
      .click();
    await expect
      .poll(() => page.locator(".session-item").count())
      .toBeLessThan(count);
  }
}
try {
  await launch();
  await expect(page.locator(".session-item .running")).toHaveCount(1, {
    timeout: 20000,
  });
  const a = await focusedId(),
    sa = await state(a, "a", "ALPHA");
  await page.keyboard.press("Control+Alt+v");
  await expect(page.locator(".session-item .running")).toHaveCount(2, {
    timeout: 20000,
  });
  const b = await focusedId(),
    sb = await state(b, "b", "BETA");
  await page.keyboard.press("Control+Alt+s");
  await expect(page.locator(".session-item .running")).toHaveCount(3, {
    timeout: 20000,
  });
  const c = await focusedId(),
    sc = await state(c, "c", "GAMMA");
  expect(new Set([sa.pid, sb.pid, sc.pid]).size).toBe(3);
  const ba = await pane(a).boundingBox(),
    bb = await pane(b).boundingBox(),
    bc = await pane(c).boundingBox();
  expect(bb.x).toBeGreaterThan(ba.x + ba.width);
  expect(bc.y).toBeGreaterThan(bb.y + bb.height);
  checks.push(
    "Three independent real PTYs form a nested left/right + up/down split tree",
  );
  const nestedB = await state(b, "nested-b");
  const vertical = page.getByRole("separator", { name: "调整左右分屏" });
  await vertical.focus();
  for (let i = 0; i < 4; i++) await page.keyboard.press("ArrowRight");
  const horizontal = page.getByRole("separator", { name: "调整上下分屏" });
  await horizontal.focus();
  for (let i = 0; i < 4; i++) await page.keyboard.press("ArrowDown");
  await page.waitForTimeout(200);
  const resized = await state(b, "resized-b");
  expect(resized.pid).toBe(sb.pid);
  expect(resized.columns).toBeLessThan(nestedB.columns);
  expect(resized.rows).toBeGreaterThan(nestedB.rows);
  checks.push(
    "Nested split dividers update real ConPTY columns/rows without restarting a Shell",
  );
  const png = await page.evaluate(() => {
    const canvas = document.createElement("canvas");
    canvas.width = 300;
    canvas.height = 100;
    const ctx = canvas.getContext("2d");
    ["#ed8459", "#64ce9a", "#639bf2"].forEach((color, i) => {
      ctx.fillStyle = color;
      ctx.fillRect(i * 100, 0, 100, 100);
    });
    return canvas.toDataURL().split(",")[1];
  });
  const image = resolve(run, "rgb.png");
  await writeFile(image, Buffer.from(png, "base64"));
  async function draw(id, protocol) {
    await shell(
      id,
      `Clear-Host; & ${quote(cli)} image ${quote(image)} --protocol ${protocol} --width 18`,
    );
    await expect
      .poll(
        () =>
          ink(
            id,
            protocol === "kitty"
              ? ".lumen-kitty-layer"
              : ".xterm-image-layer-top",
          ),
        { timeout: 15000 },
      )
      .toBeGreaterThan(500);
  }
  await draw(a, "kitty");
  await draw(b, "sixel");
  await shell(
    c,
    "Clear-Host; Write-Host 'Independent Shell C - no image content'",
  );
  expect(await ink(c, ".lumen-kitty-layer, .xterm-image-layer-top")).toBe(0);
  for (const id of [a, b])
    expect(await pane(id).evaluate((el) => getComputedStyle(el).overflow)).toBe(
      "hidden",
    );
  await page.screenshot({ path: resolve(output, "01-nested-images.png") });
  checks.push(
    "Kitty and SIXEL simultaneously render in isolated clipped tiled windows",
  );
  const domA = await pane(a).locator(".xterm").elementHandle();
  await pane(a).getByRole("button", { name: "浮动窗口", exact: true }).click();
  await expect.poll(() => ink(a, ".lumen-kitty-layer")).toBeGreaterThan(500);
  await pane(a).getByRole("button", { name: "停靠窗口", exact: true }).click();
  expect(await domA.evaluate((el) => el.isConnected)).toBe(true);
  expect((await state(a, "after-float")).pid).toBe(sa.pid);
  checks.push(
    "Tiled-to-floating-to-tiled transitions keep the same xterm, Shell PID and Kitty store",
  );
  const signal = resolve(run, "hidden.txt");
  await shell(
    c,
    `Start-Sleep -Milliseconds 600; [IO.File]::WriteAllText(${quote(signal)}, 'background-done')`,
  );
  await page.getByRole("button", { name: "新建工作区", exact: true }).click();
  await expect(page.locator(".terminal-layer:visible")).toHaveCount(0);
  expect(await file(signal)).toBe("background-done");
  await expect(
    page.locator(".lumen-kitty-layer:visible, .xterm-image-layer-top:visible"),
  ).toHaveCount(0);
  await page.getByRole("button", { name: "重命名工作区", exact: true }).click();
  await page.getByRole("textbox", { name: "工作区名称" }).fill("分析");
  await page.getByRole("textbox", { name: "工作区名称" }).press("Enter");
  await page.keyboard.press("Control+Shift+t");
  await expect(page.locator(".session-item .running")).toHaveCount(4, {
    timeout: 20000,
  });
  const d = await focusedId(),
    sd = await state(d, "d", "DELTA");
  await page.getByRole("tab", { name: "工作区 1", exact: true }).click();
  expect((await state(c, "hidden-c")).pid).toBe(sc.pid);
  checks.push(
    "Workspace tabs hide all graphics while their Shells continue running in the background",
  );
  await page
    .getByRole("combobox", { name: "移动当前终端到工作区" })
    .selectOption({ label: "分析" });
  await expect(
    page.getByRole("tab", { name: "分析", exact: true }),
  ).toHaveAttribute("aria-selected", "true");
  expect((await state(c, "moved-c")).pid).toBe(sc.pid);
  checks.push(
    "Moving a live terminal between workspaces retains its PID and variables",
  );
  await page.getByRole("button", { name: "保存布局", exact: true }).click();
  const saved = await page.evaluate(() =>
    localStorage.getItem("lumen.workspace-layout.v1"),
  );
  await pane(c).getByRole("button", { name: "浮动窗口", exact: true }).click();
  await page.getByRole("button", { name: "恢复布局", exact: true }).click();
  await expect(pane(c)).toHaveClass(/tiled-window/);
  expect((await state(c, "restored-c")).pid).toBe(sc.pid);
  expect(await domA.evaluate((el) => el.isConnected)).toBe(true);
  expect(
    await page.evaluate(() =>
      localStorage.getItem("lumen.workspace-layout.v1"),
    ),
  ).toBe(saved);
  checks.push(
    "Save and in-process restore preserve nested topology, tabs and all matching live PTYs",
  );
  await page.keyboard.press("Control+Alt+n");
  await expect(page.locator(".session-item .running")).toHaveCount(5, {
    timeout: 20000,
  });
  const e = await focusedId(),
    se = await state(e, "extra", "EXTRA");
  await page.getByRole("button", { name: "恢复布局", exact: true }).click();
  await expect(pane(e)).toBeVisible();
  expect((await state(e, "extra-restored")).pid).toBe(se.pid);
  await pane(e).getByRole("button", { name: "关闭窗口", exact: true }).click();
  await page.getByRole("button", { name: "结束会话", exact: true }).click();
  await expect.poll(() => alive(se.pid), { timeout: 10000 }).toBe(false);
  checks.push(
    "Live restore retains unsaved extra sessions instead of silently terminating them",
  );
  await page.getByRole("button", { name: "原位编辑示例" }).click();
  await expect(page.locator(".session-item .running")).toHaveCount(5, {
    timeout: 20000,
  });
  const nvim = await focusedId();
  await pane(nvim)
    .getByRole("button", { name: "最大化窗口", exact: true })
    .click();
  await expect(
    pane(nvim).locator(".terminal-rich-item.rich-math .katex").first(),
  ).toBeVisible({ timeout: 20000 });
  const pidFile = resolve(run, "nvim-pid.txt");
  await shell(
    nvim,
    `:lua vim.fn.writefile({tostring(vim.fn.getpid())}, ${JSON.stringify(pidFile.replaceAll("\\", "/"))})`,
  );
  const nvimPid = Number((await file(pidFile)).trim());
  expect(alive(nvimPid)).toBe(true);
  await shell(nvim, ":normal! 7Gzt");
  await page.keyboard.press("Control+Alt+f");
  await expect(
    pane(nvim).locator(".terminal-rich-item.rich-math .katex").first(),
  ).toBeVisible({ timeout: 15000 });
  await pane(nvim)
    .getByRole("button", { name: "停靠窗口", exact: true })
    .click();
  await pane(nvim)
    .getByRole("button", { name: "最大化窗口", exact: true })
    .click();
  await expect(
    pane(nvim).locator(".terminal-rich-item.rich-math .katex").first(),
  ).toBeVisible({ timeout: 15000 });
  await page.screenshot({ path: resolve(output, "02-workspace-formula.png") });
  checks.push(
    "Real Neovim formula anchors survive tiled zoom, document scroll, float and dock",
  );
  await shell(nvim, ":normal! 18Gzt");
  await expect(
    pane(nvim).locator(".terminal-rich-item.rich-image img"),
  ).toBeVisible({ timeout: 15000 });
  await page.keyboard.press("Control+Alt+f");
  await expect(
    pane(nvim).locator(".terminal-rich-item.rich-image img"),
  ).toBeVisible({ timeout: 15000 });
  expect(alive(nvimPid)).toBe(true);
  checks.push(
    "Neovim inline image remains in the same live editor after tiled/floating transitions",
  );
  await page
    .getByRole("button", { name: "关闭工作区 分析", exact: true })
    .click();
  await page.getByRole("button", { name: "取消", exact: true }).click();
  expect(alive(nvimPid)).toBe(true);
  await page
    .getByRole("button", { name: "关闭工作区 分析", exact: true })
    .click();
  await page
    .getByRole("button", { name: "关闭工作区并结束会话", exact: true })
    .click();
  for (const pid of [sc.pid, sd.pid, nvimPid])
    await expect.poll(() => alive(pid), { timeout: 15000 }).toBe(false);
  expect(alive(sa.pid)).toBe(true);
  expect(alive(sb.pid)).toBe(true);
  await expect(page.locator(".terminal-rich-item")).toHaveCount(0);
  await expect(page.locator(".session-item")).toHaveCount(2);
  checks.push(
    "Workspace close confirms first, kills only its own Shells/editor, and removes every overlay",
  );
  await draw(a, "kitty");
  await draw(b, "sixel");
  await shell(b, "exit");
  await expect(pane(b)).toHaveCount(0, { timeout: 15000 });
  await expect.poll(() => ink(b, ".xterm-image-layer-top")).toBe(0);
  await expect(
    page.getByRole("separator", { name: "调整左右分屏" }),
  ).toHaveCount(0);
  expect((await state(a, "surviving-a")).pid).toBe(sa.pid);
  checks.push(
    "Successful Shell EOF removes SIXEL and collapses its split automatically without killing its sibling",
  );

  // Save a new mixed layout, shut down its owned PTYs through the UI, then start
  // another executable process with the same WebView profile to test disk persistence.
  await page.keyboard.press("Control+Alt+n");
  await expect(page.locator(".session-item .running")).toHaveCount(2, {
    timeout: 20000,
  });
  const f = await focusedId(),
    sf = await state(f, "restart-f", "FLOATING");
  await page.keyboard.press("Control+Alt+s");
  await expect(page.locator(".session-item .running")).toHaveCount(3, {
    timeout: 20000,
  });
  const g = await focusedId(),
    sg = await state(g, "restart-g", "RESTART");
  await page.getByRole("button", { name: "新建工作区", exact: true }).click();
  await page.getByRole("tab", { name: "工作区 1", exact: true }).click();
  await page.getByRole("button", { name: "保存布局", exact: true }).click();
  const persisted = await page.evaluate(() =>
    localStorage.getItem("lumen.workspace-layout.v1"),
  );
  await closeAll();
  for (const pid of [sa.pid, sf.pid, sg.pid])
    await expect.poll(() => alive(pid), { timeout: 10000 }).toBe(false);
  app.kill();
  await browser.close().catch(() => {});
  browser = undefined;
  await expect
    .poll(
      async () => {
        try {
          await fetch("http://127.0.0.1:9233/json/version");
          return true;
        } catch {
          return false;
        }
      },
      { timeout: 15000 },
    )
    .toBe(false);
  await launch();
  await expect(page.locator(".session-item .running")).toHaveCount(3, {
    timeout: 25000,
  });
  await expect(page.getByRole("tab")).toHaveCount(2);
  await expect(page.locator(".floating-window:visible")).toHaveCount(1);
  await expect(
    page.getByRole("separator", { name: "调整上下分屏" }),
  ).toHaveCount(1);
  expect(
    await page.evaluate(() =>
      localStorage.getItem("lumen.workspace-layout.v1"),
    ),
  ).toBe(persisted);
  const fresh = await state(a, "fresh-a");
  // Windows can reuse the numeric PID once the previous process is gone.
  // We already checked termination above; include creation time in identity.
  expect(fresh.started).toMatch(/^\d+$/);
  expect(`${fresh.pid}:${fresh.started}`).not.toBe(`${sa.pid}:${sa.started}`);
  expect(fresh.token).toBe(null);
  checks.push(
    "Executable restart restores saved tabs, split direction and floats with new processes, never old commands",
  );
  await draw(a, "kitty");
  await draw(g, "sixel");
  const freshFloat = await state(f, "fresh-f", "RESTORED");
  expect(freshFloat.started).toMatch(/^\d+$/);
  expect(`${freshFloat.pid}:${freshFloat.started}`).not.toBe(
    `${sf.pid}:${sf.started}`,
  );
  const screenshotReady = resolve(run, "screenshot-ready.txt");
  await shell(
    f,
    `Clear-Host; Write-Host 'Restored floating terminal - fresh process'; [IO.File]::WriteAllText(${quote(screenshotReady)}, 'ready')`,
  );
  await file(screenshotReady);
  await page.waitForTimeout(150); // Allow the completed Shell output to paint for the screenshot.
  await page.screenshot({ path: resolve(output, "03-restored-layout.png") });
  await closeAll();
  await expect(
    page.locator(
      ".lumen-kitty-layer, .xterm-image-layer-top, .terminal-rich-item",
    ),
  ).toHaveCount(0);
  checks.push(
    "Restored Kitty/SIXEL terminals render correctly and workspace close cleans every restored layer",
  );
  if (/PAGE ERROR:/.test(logs)) throw new Error(logs);
  await writeFile(
    resolve(output, "result.json"),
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
      .screenshot({ path: resolve(output, "failure.png") })
      .catch(() => {});
  await writeFile(
    resolve(output, "failure.log"),
    `${error}\n${logs}\nPassed: ${checks.join("; ")}`,
  );
  throw error;
} finally {
  if (page && app?.exitCode === null) await closeAll().catch(() => {});
  app?.kill();
  if (browser) await browser.close().catch(() => {});
}
import { fullUi } from "./full-ui.mjs";
