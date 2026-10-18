// Real WebView2 + independent Windows PTYs; no Zellij process or UI mock.
import { chromium, expect } from "@playwright/test";
import { spawn } from "node:child_process";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import { resolve, dirname } from "node:path";
import { randomUUID, createHash } from "node:crypto";

const output = resolve("native-test-results/floating");
const run = resolve(output, randomUUID());
await mkdir(run, { recursive: true });
const appPath = resolve(
  process.env.LUMEN_APP || "src-tauri/target/release/lumen-terminal.exe",
);
const appHash = createHash("sha256")
  .update(await readFile(appPath))
  .digest("hex");
const cli = resolve(dirname(appPath), "lumen-cli.exe");
const app = spawn(appPath, [], {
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
    WEBVIEW2_USER_DATA_FOLDER: resolve(output, "profile"),
    WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS:
      "--remote-debugging-port=9232 --remote-debugging-address=127.0.0.1",
  },
});
let browser,
  page,
  launchError,
  logs = "";
const checks = [];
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
const alive = (pid) => {
  try {
    process.kill(pid, 0);
    return true;
  } catch {
    return false;
  }
};
try {
  for (let i = 0; i < 80; i++) {
    if (launchError) throw launchError;
    if (app.exitCode !== null) throw new Error(`App exited: ${logs}`);
    try {
      if ((await fetch("http://127.0.0.1:9232/json/version")).ok) break;
    } catch {}
    await new Promise((r) => setTimeout(r, 500));
  }
  browser = await chromium.connectOverCDP("http://127.0.0.1:9232");
  page = browser.contexts()[0].pages()[0];
  await fullUi(page);
  page.on("pageerror", (e) => {
    logs += `\nPAGE ERROR: ${e.message}`;
  });
  await expect(page.locator(".session-item .running")).toHaveCount(1, {
    timeout: 20000,
  });
  const dockId = await page
    .locator(".terminal-layer")
    .getAttribute("data-pane-id");
  const byId = (id) => page.locator(`[data-pane-id="${id}"]`);
  async function shell(pane, text) {
    await pane.locator(".xterm-helper-textarea").focus();
    await page.keyboard.insertText(text);
    await page.keyboard.press("Enter");
  }
  async function state(pane, name, prefix = "") {
    const file = resolve(run, `${name}.json`);
    await shell(
      pane,
      `${prefix} [IO.File]::WriteAllText(${quote(file)}, (@{pid=$PID; token=$lumenToken; columns=[Console]::WindowWidth; rows=[Console]::WindowHeight} | ConvertTo-Json -Compress))`,
    );
    let result;
    await expect
      .poll(
        async () => {
          try {
            result = JSON.parse(await readFile(file, "utf8"));
            return true;
          } catch {
            return false;
          }
        },
        { timeout: 15000 },
      )
      .toBe(true);
    return result;
  }
  async function ink(pane, selector) {
    return pane.locator(selector).evaluateAll((nodes) =>
      nodes.reduce((n, c) => {
        if (!c.width || !c.height) return n;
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
              n++;
        return n;
      }, 0),
    );
  }
  async function resize(pane, dx, dy) {
    const corner = await pane.locator('[data-edge="se"]').boundingBox();
    await page.mouse.move(corner.x + 5, corner.y + 5);
    await page.mouse.down();
    await page.mouse.move(corner.x + 5 + dx, corner.y + 5 + dy, { steps: 8 });
    await page.mouse.up();
    await page.waitForTimeout(250); // PTY fit is intentionally debounced 60 ms.
  }
  const dock = byId(dockId);
  await shell(
    dock,
    "Set-PSReadLineOption -HistorySaveStyle SaveNothing; $lumenToken='BACKGROUND'",
  );
  const background = await state(dock, "background");
  await shell(
    dock,
    "Clear-Host; Write-Host 'Lumen / independent terminal workspace' -ForegroundColor Green",
  );
  await page.keyboard.press("Control+Alt+n");
  await expect(page.locator(".session-item .running")).toHaveCount(2, {
    timeout: 20000,
  });
  const floatId = await page
    .locator(".floating-window")
    .getAttribute("data-pane-id");
  const float = byId(floatId);
  const terminal = await float.locator(".xterm").elementHandle();
  await shell(
    float,
    "Set-PSReadLineOption -HistorySaveStyle SaveNothing; $lumenToken='FLOAT_ONE'",
  );
  const original = await state(float, "original");
  expect(original.pid).not.toBe(background.pid);
  expect(original.token).toBe("FLOAT_ONE");
  checks.push(
    "Floating and docked terminals own distinct real PowerShell processes",
  );

  const png = await page.evaluate(() => {
    const canvas = document.createElement("canvas");
    canvas.width = 300;
    canvas.height = 100;
    const c = canvas.getContext("2d");
    c.fillStyle = "#ec8b4e";
    c.fillRect(0, 0, 100, 100);
    c.fillStyle = "#60ce98";
    c.fillRect(100, 0, 100, 100);
    c.fillStyle = "#729deb";
    c.fillRect(200, 0, 100, 100);
    return canvas.toDataURL().split(",")[1];
  });
  const imagePath = resolve(run, "image.png");
  await writeFile(imagePath, Buffer.from(png, "base64"));
  async function draw(pane, protocol) {
    await shell(
      pane,
      `Clear-Host; & ${quote(cli)} image ${quote(imagePath)} --protocol ${protocol} --width 28`,
    );
    await expect
      .poll(
        () =>
          ink(
            pane,
            protocol === "kitty"
              ? ".lumen-kitty-layer"
              : ".xterm-image-layer-top",
          ),
        { timeout: 15000 },
      )
      .toBeGreaterThan(1000);
  }
  await draw(float, "kitty");
  checks.push("Kitty image bytes render inside a real floating PTY");
  const start = await float.boundingBox(),
    title = await float.locator(".floating-title").boundingBox();
  await page.mouse.move(title.x + 10, title.y + 7);
  await page.mouse.down();
  await page.mouse.move(title.x + 55, title.y + 27, { steps: 8 });
  await page.mouse.up();
  expect((await float.boundingBox()).x).toBeCloseTo(start.x + 45);
  await resize(float, -100, -40);
  await expect
    .poll(() => ink(float, ".lumen-kitty-layer"))
    .toBeGreaterThan(1000);
  const resized = await state(float, "resized");
  expect(resized.pid).toBe(original.pid);
  expect(resized.token).toBe(original.token);
  expect(resized.columns).toBeLessThan(original.columns);
  checks.push(
    "Drag/resize retain Kitty pixels and Shell PID while changing actual ConPTY columns",
  );

  const hiddenFile = resolve(run, "hidden.json");
  await shell(
    float,
    `Start-Sleep -Milliseconds 600; $lumenToken='HIDDEN_OUTPUT'; [IO.File]::WriteAllText(${quote(hiddenFile)}, 'done')`,
  );
  await page.keyboard.press("Control+Alt+h");
  await expect(float).toBeHidden();
  await expect
    .poll(() => readFile(hiddenFile, "utf8").catch(() => ""), {
      timeout: 15000,
    })
    .toBe("done");
  await page.keyboard.press("Control+Alt+h");
  const afterHidden = await state(float, "after-hidden");
  expect(afterHidden.pid).toBe(original.pid);
  expect(afterHidden.token).toBe("HIDDEN_OUTPUT");
  checks.push(
    "Hidden floating PTY continues executing; show restores its state and focus",
  );
  await page.keyboard.press("Control+Alt+f");
  await expect(float).toHaveClass(/docked-window/);
  await page.keyboard.press("Control+Alt+f");
  await expect(float).toHaveClass(/floating-window/);
  await float.getByRole("button", { name: "最大化窗口" }).click();
  await expect(float).toHaveClass(/maximized/);
  await float.getByRole("button", { name: "还原窗口" }).click();
  const restored = await state(float, "restored");
  expect(restored.pid).toBe(original.pid);
  expect(restored.token).toBe("HIDDEN_OUTPUT");
  expect(await terminal.evaluate((el) => el.isConnected)).toBe(true);
  checks.push(
    "Dock/float/maximize/restore preserve the same xterm DOM and Shell process",
  );

  await draw(float, "kitty");
  await page.keyboard.press("Control+Alt+n");
  await expect(page.locator(".session-item .running")).toHaveCount(3, {
    timeout: 20000,
  });
  const secondId = await page
    .locator(".floating-window.focused")
    .getAttribute("data-pane-id");
  const second = byId(secondId);
  await shell(second, "Set-PSReadLineOption -HistorySaveStyle SaveNothing");
  await draw(second, "sixel");
  expect(await ink(float, ".lumen-kitty-layer")).toBeGreaterThan(1000);
  expect(await ink(dock, ".lumen-kitty-layer, .xterm-image-layer-top")).toBe(0);
  checks.push(
    "Two simultaneous floating terminals isolate Kitty and SIXEL image stores from the background",
  );
  await resize(second, -80, -30);
  const secondTitle = await second.locator(".floating-title").boundingBox();
  await page.mouse.move(secondTitle.x + 10, secondTitle.y + 7);
  await page.mouse.down();
  await page.mouse.move(secondTitle.x + 210, secondTitle.y + 77, { steps: 8 });
  await page.mouse.up();
  await expect
    .poll(() => ink(second, ".xterm-image-layer-top"))
    .toBeGreaterThan(1000);
  await page.screenshot({ path: resolve(output, "01-floating-images.png") });
  checks.push(
    "SIXEL remains visible after floating-window resize; overlapping screenshot captured",
  );

  await page.locator(".session-item").nth(1).locator("button").first().click();
  await expect(float).toHaveClass(/focused/);
  const covered = await second.boundingBox();
  const top = await float.boundingBox();
  const hit = await page.evaluate(
    ({ x, y }) =>
      document
        .elementFromPoint(x, y)
        ?.closest(".terminal-layer")
        ?.getAttribute("data-pane-id"),
    {
      x: Math.max(covered.x, top.x) + 40,
      y: Math.max(covered.y, top.y) + 50,
    },
  );
  expect(hit).toBe(floatId);
  checks.push(
    "Focus raises the whole terminal including image layers above overlapping siblings",
  );
  await float.getByRole("button", { name: "关闭窗口" }).click();
  await expect(
    page.getByRole("dialog", { name: "关闭终端确认" }),
  ).toBeVisible();
  expect(alive(original.pid)).toBe(true);
  await page.getByRole("button", { name: "取消", exact: true }).click();
  await expect(float).toBeVisible();
  await float.getByRole("button", { name: "关闭窗口" }).click();
  await page.getByRole("button", { name: "结束会话", exact: true }).click();
  await expect(float).toHaveCount(0);
  await expect.poll(() => alive(original.pid), { timeout: 10000 }).toBe(false);
  expect(await terminal.evaluate((el) => el.isConnected)).toBe(false);
  await expect
    .poll(() => ink(second, ".xterm-image-layer-top"))
    .toBeGreaterThan(1000);
  checks.push(
    "Confirmed close terminates only that Shell and removes its graphics; cancel does not",
  );
  await shell(second, "exit");
  await expect(second).toHaveCount(0, { timeout: 10000 });
  await expect.poll(() => ink(second, ".xterm-image-layer-top")).toBe(0);
  const survivor = await state(dock, "survivor");
  expect(survivor.pid).toBe(background.pid);
  expect(survivor.token).toBe("BACKGROUND");
  checks.push(
    "Shell exit clears SIXEL; the original background Shell remains alive and unchanged",
  );

  await page.getByRole("button", { name: "原位编辑示例" }).click();
  const nvim = page.locator(".docked-window.focused:visible");
  await expect(
    nvim.locator(".terminal-rich-item.rich-math .katex").first(),
  ).toBeVisible({ timeout: 20000 });
  const nvimId = await nvim.getAttribute("data-pane-id");
  await page.keyboard.press("Control+Alt+f");
  const editor = byId(nvimId);
  await expect(
    editor.locator(".terminal-rich-item.rich-math .katex").first(),
  ).toBeVisible({ timeout: 15000 });
  await editor.getByRole("button", { name: "最大化窗口" }).click();
  await shell(editor, ":normal! 7Gzt");
  await expect(
    editor.locator(".terminal-rich-item.rich-math .katex").first(),
  ).toBeVisible();
  await editor.getByRole("button", { name: "还原窗口" }).click();
  await expect(
    editor.locator(".terminal-rich-item.rich-math .katex").first(),
  ).toBeVisible();
  await page.screenshot({ path: resolve(output, "02-floating-neovim.png") });
  checks.push(
    "Real isolated Neovim retains inline KaTeX after float, maximize and document scroll",
  );
  await shell(editor, ":qa!");
  await expect(editor).toHaveCount(0, { timeout: 10000 });
  await expect(editor.locator(".terminal-rich-item")).toHaveCount(0);
  checks.push("Neovim exit clears inline rich content in the floating window");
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
  app.kill();
  if (browser) await browser.close().catch(() => {});
}
import { fullUi } from "./full-ui.mjs";
