// Acceptance through the default UI and actual ConPTY keyboard input.
import { chromium, expect } from "@playwright/test";
import { spawn } from "node:child_process";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import { dirname, resolve, join } from "node:path";
import { createHash, randomUUID } from "node:crypto";
const output = resolve("native-test-results/compact"),
  run = join(output, randomUUID());
await mkdir(run, { recursive: true });
const appPath = resolve(
  process.env.LUMEN_APP || "src-tauri/target/release/lumen-terminal.exe",
);
const appHash = createHash("sha256")
  .update(await readFile(appPath))
  .digest("hex");
const cli = join(dirname(appPath), "lumen-cli.exe");
const quote = (s) => "'" + s.replaceAll("'", "''") + "'";
const lua = (s) => JSON.stringify(s.replaceAll("\\", "/"));
const checks = [],
  pids = [];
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
      { timeout: 20000 },
    )
    .toBe(true);
  return value;
}
const pane = (id) => page.locator(`[data-pane-id="${id}"]`);
const focused = () => page.locator(".terminal-layer.focused:visible");
const focusedId = () => focused().getAttribute("data-pane-id");
async function chord(prefix, key) {
  await page.keyboard.press(`Control+${prefix}`);
  await page.keyboard.press(key);
}
async function shell(id, command) {
  await pane(id).locator(".xterm-helper-textarea").focus();
  await page.keyboard.insertText(command);
  await page.keyboard.press("Enter");
}
async function state(id) {
  const path = join(run, randomUUID() + ".json");
  await shell(
    id,
    `Set-PSReadLineOption -HistorySaveStyle SaveNothing; [IO.File]::WriteAllText(${quote(path)}, (@{pid=$PID; cols=[Console]::WindowWidth; rows=[Console]::WindowHeight} | ConvertTo-Json -Compress))`,
  );
  return JSON.parse(await file(path));
}
async function ink(id, selector) {
  return pane(id)
    .locator(selector)
    .evaluateAll((nodes) =>
      nodes.reduce((sum, c) => {
        if (!c.width || !c.height) return sum;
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
              sum++;
        return sum;
      }, 0),
    );
}
async function ex(command) {
  await focused().locator(".xterm-helper-textarea").focus();
  await page.keyboard.press("Escape");
  await page.keyboard.insertText(":" + command);
  await page.keyboard.press("Enter");
}
async function closeAll() {
  if (await page.locator('[data-key-mode="locked"]').count())
    await page.keyboard.press("Control+g");
  await page.keyboard.press("Escape");
  for (
    let i = 0;
    i < 8 && (await page.locator(".terminal-layer").count());
    i++
  ) {
    await page.getByRole("tab").first().click();
    await chord("t", "x");
    await page.keyboard.press("Enter");
    await expect(page.getByRole("dialog")).toHaveCount(0);
  }
}
try {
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
      WEBVIEW2_USER_DATA_FOLDER: join(run, "profile"),
      WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS:
        "--remote-debugging-port=9235 --remote-debugging-address=127.0.0.1",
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
      if ((await fetch("http://127.0.0.1:9235/json/version")).ok) break;
    } catch {}
    await new Promise((r) => setTimeout(r, 500));
  }
  browser = await chromium.connectOverCDP("http://127.0.0.1:9235");
  page = browser.contexts()[0].pages()[0];
  page.on("pageerror", (e) => {
    logs += `\nPAGE ERROR: ${e.message}`;
  });
  await expect(page.locator(".session-item .running")).toHaveCount(1, {
    timeout: 20000,
  });
  await expect(page.locator(".app-shell")).toHaveClass(/compact-ui/);
  const a = await focusedId(),
    sa = await state(a);
  pids.push(sa.pid);
  const bounds = await page.locator(".terminal-stack").boundingBox();
  const view = await page.evaluate(() => ({
    width: innerWidth,
    height: innerHeight,
  }));
  expect(bounds.width).toBe(view.width);
  expect(bounds.height).toBeGreaterThan(view.height - 55);
  await expect(pane(a).locator(".floating-titlebar")).toBeHidden();
  const screenReady = join(run, "screen-ready.txt");
  await shell(
    a,
    `Clear-Host; Write-Host 'Lumen 0.9 - terminal-first workspace'; Write-Host 'Ctrl P: panes   Ctrl T: tabs   Alt F: floating panes   Ctrl G: passthrough'; [IO.File]::WriteAllText(${quote(screenReady)}, 'ready')`,
  );
  await file(screenReady);
  // The command marker precedes the PTY output consumer's next paint.
  await page.waitForTimeout(200);
  await page.screenshot({ path: join(output, "01-compact-single.png") });
  checks.push(
    "Default compact workspace fills client area with no tile headers or outer dashboard",
  );
  await chord("p", "r");
  await expect(page.locator(".session-item .running")).toHaveCount(2, {
    timeout: 20000,
  });
  const b = await focusedId(),
    sb = await state(b);
  pids.push(sb.pid);
  expect(sb.cols).toBeLessThan(sa.cols);
  expect((await state(a)).pid).toBe(sa.pid);
  await pane(b).locator(".xterm-helper-textarea").focus();
  await chord("p", "d");
  await expect(page.locator(".session-item .running")).toHaveCount(3, {
    timeout: 20000,
  });
  const c = await focusedId(),
    sc = await state(c);
  pids.push(sc.pid);
  expect(sc.rows).toBeLessThan(sb.rows);
  checks.push(
    "Ctrl P r/d creates actual nested PowerShell terminals and resizes ConPTY",
  );
  await chord("n", "k");
  await page.keyboard.press("k");
  await page.keyboard.press("Escape");
  let resized;
  await expect
    .poll(async () => {
      resized = await state(c);
      return resized.rows;
    })
    .toBeGreaterThan(sc.rows);
  expect(resized.pid).toBe(sc.pid);
  expect(resized.rows).toBeGreaterThan(sc.rows);
  checks.push(
    "Ctrl N directional resizing updates real PTY rows while retaining PID",
  );
  await chord("h", "h");
  await page.keyboard.press("Escape");
  expect((await pane(c).boundingBox()).x).toBe(0);
  await chord("h", "l");
  await page.keyboard.press("Escape");
  await chord("p", "h");
  expect(await focusedId()).toBe(a);
  await page.keyboard.press("Escape");
  checks.push(
    "Ctrl H spatial pane moves and Ctrl P focus preserve xterm identity",
  );
  const png = await page.evaluate(() => {
    const canvas = document.createElement("canvas");
    canvas.width = 300;
    canvas.height = 90;
    const ctx = canvas.getContext("2d");
    ["#ed8459", "#64ce9a", "#639bf2"].forEach((color, i) => {
      ctx.fillStyle = color;
      ctx.fillRect(i * 100, 0, 100, 90);
    });
    return canvas.toDataURL().split(",")[1];
  });
  const image = join(run, "rgb.png");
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
    "Clear-Host; Write-Host 'Ctrl P r / d: split    Ctrl N: resize    Ctrl H: move'",
  );
  await page.screenshot({ path: join(output, "02-compact-images.png") });
  checks.push(
    "Kitty and SIXEL render real colored pixels in compact headerless tiled panes",
  );
  await pane(a).locator(".xterm-helper-textarea").focus();
  const dom = await pane(a).locator(".xterm").elementHandle();
  await chord("p", "e");
  expect(
    (await pane(a).locator(".floating-titlebar").boundingBox()).height,
  ).toBeLessThanOrEqual(20);
  await expect.poll(() => ink(a, ".lumen-kitty-layer")).toBeGreaterThan(500);
  await chord("p", "e");
  expect(await dom.evaluate((el) => el.isConnected)).toBe(true);
  expect((await state(a)).pid).toBe(sa.pid);
  checks.push(
    "Ctrl P e float/embed keeps the same xterm, Shell PID and Kitty image data",
  );
  await page.keyboard.press("Alt+f");
  await expect(page.locator(".session-item .running")).toHaveCount(4, {
    timeout: 20000,
  });
  const d = await focusedId(),
    sd = await state(d);
  pids.push(sd.pid);
  await draw(d, "kitty");
  await page.keyboard.press("Alt+f");
  await expect(pane(d)).toBeHidden();
  await page.keyboard.press("Alt+f");
  await expect(pane(d)).toBeVisible();
  expect((await state(d)).pid).toBe(sd.pid);
  checks.push(
    "Alt F creates the first float and hides/reveals it without interrupting its process",
  );
  const notes = join(run, "formula.md");
  await writeFile(
    notes,
    "# Compact Neovim\n\n$$\nE = mc^2\n$$\n\n![Image](rgb.png)\n",
  );
  await shell(d, `nvim ${quote(notes)}`);
  const math = pane(d).locator(".rich-math .katex").first();
  await expect(math).toBeVisible({ timeout: 15000 });
  await chord("p", "e");
  await expect(math).toBeVisible({ timeout: 15000 });
  await chord("p", "e");
  await expect(math).toBeVisible({ timeout: 15000 });
  await page.screenshot({ path: join(output, "03-compact-nvim.png") });
  checks.push(
    "Bare nvim automatically loads formula rendering through compact float/embed transitions",
  );
  await ex(
    "lua vim.keymap.set('n', '<C-p>', function() vim.g.lumen_key_probe = 'received' end)",
  );
  await page.keyboard.press("Control+g");
  await page.keyboard.press("Control+p");
  await page.keyboard.press("Control+g");
  const probe = join(run, "key-probe.json");
  await ex(
    `lua vim.fn.writefile({vim.json.encode({key=vim.g.lumen_key_probe, pid=vim.fn.getpid()})}, ${lua(probe)})`,
  );
  const nv = JSON.parse(await file(probe));
  pids.push(nv.pid);
  expect(nv.key).toBe("received");
  expect(await page.locator(".terminal-layer").count()).toBe(4);
  await ex("normal! 7Gzt");
  await expect(pane(d).locator(".rich-image img")).toBeVisible({
    timeout: 15000,
  });
  checks.push(
    "Ctrl G passes real Ctrl P to Neovim; local image plugin still renders",
  );
  await chord("t", "n");
  await expect(page.locator(".session-item .running")).toHaveCount(5, {
    timeout: 20000,
  });
  const e = await focusedId(),
    se = await state(e);
  pids.push(se.pid);
  await chord("t", "r");
  const name = page.getByRole("textbox", { name: "工作区名称" });
  await name.fill("键盘工作区");
  await name.press("Enter");
  await chord("t", "r");
  await name.fill("取消重命名");
  await name.press("Escape");
  await expect(
    page.getByRole("tab", { name: "键盘工作区", exact: true }),
  ).toHaveAttribute("aria-selected", "true");
  await chord("t", "1");
  expect(alive(nv.pid)).toBe(true);
  await chord("t", "Tab");
  await page.keyboard.press("Escape");
  expect(await focusedId()).toBe(e);
  checks.push(
    "Ctrl T creates, renames and switches tabs while hidden Neovim remains alive",
  );
  const currentDom = await pane(e).locator(".xterm").elementHandle();
  await page.keyboard.press("Control+Shift+h");
  await expect(page.locator(".sidebar")).toBeVisible();
  await page.keyboard.press("Control+Shift+h");
  await expect(page.locator(".sidebar")).toBeHidden();
  await page.keyboard.press("Control+Shift+s");
  expect(
    await page.evaluate(
      () => !!localStorage.getItem("lumen.workspace-layout.v1"),
    ),
  ).toBe(true);
  expect(await currentDom.evaluate((el) => el.isConnected)).toBe(true);
  expect((await state(e)).pid).toBe(se.pid);
  checks.push(
    "Compact/full UI toggle and keyboard layout save keep original terminal process",
  );
  await chord("p", "x");
  await page.keyboard.press("Escape");
  expect(alive(se.pid)).toBe(true);
  await chord("p", "x");
  await page.keyboard.press("Enter");
  await expect.poll(() => alive(se.pid), { timeout: 15000 }).toBe(false);
  await closeAll();
  await expect(
    page.locator(
      ".terminal-layer, .terminal-rich-item, .lumen-kitty-layer, .xterm-image-layer-top",
    ),
  ).toHaveCount(0);
  for (const pid of pids)
    await expect.poll(() => alive(pid), { timeout: 15000 }).toBe(false);
  checks.push(
    "Keyboard close cancel/confirm and tab close terminate owned children and remove all graphics",
  );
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
  if (page && app?.exitCode === null) await closeAll().catch(() => {});
  app?.kill();
  if (browser) await browser.close().catch(() => {});
}
