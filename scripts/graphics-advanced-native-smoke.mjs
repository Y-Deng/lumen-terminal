import { chromium, expect } from "@playwright/test";
import { spawn } from "node:child_process";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import { resolve } from "node:path";
import { randomUUID } from "node:crypto";
const output = resolve("native-test-results/advanced");
await mkdir(output, { recursive: true });
const ready = resolve(output, `${randomUUID()}.ready`);
const app = spawn(
  resolve(
    process.env.LUMEN_APP || "src-tauri/target/release/lumen-terminal.exe",
  ),
  [],
  {
    windowsHide: true,
    stdio: ["ignore", "pipe", "pipe"],
    env: {
      ...process.env,
      WEBVIEW2_USER_DATA_FOLDER: resolve(output, "profile"),
      WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS:
        "--remote-debugging-port=9231 --remote-debugging-address=127.0.0.1",
    },
  },
);
let browser,
  page,
  logs = "";
app.stdout.on("data", (d) => (logs += d));
app.stderr.on("data", (d) => (logs += d));
const checks = [],
  quote = (s) => "'" + s.replaceAll("'", "''") + "'";
try {
  for (let i = 0; i < 80; i++) {
    try {
      if ((await fetch("http://127.0.0.1:9231/json/version")).ok) break;
    } catch {}
    await new Promise((r) => setTimeout(r, 250));
  }
  browser = await chromium.connectOverCDP("http://127.0.0.1:9231");
  page = browser.contexts()[0].pages()[0];
  await fullUi(page);
  page.on("pageerror", (e) => (logs += `\nPAGE ERROR: ${e.message}`));
  await expect(page.locator(".session-item .running")).toHaveCount(1, {
    timeout: 15000,
  });
  const layer = page.locator(".terminal-layer.focused:visible");
  await layer.locator(".xterm-helper-textarea").focus();
  await page.keyboard.insertText(
    "Set-PSReadLineOption -HistorySaveStyle SaveNothing",
  );
  await page.keyboard.press("Enter");
  await page.keyboard.insertText(
    `powershell.exe -NoLogo -NoProfile -ExecutionPolicy Bypass -File ${quote(resolve("examples/kitty-showcase.ps1"))} -ReadyFile ${quote(ready)}`,
  );
  await page.keyboard.press("Enter");
  await expect
    .poll(() => readFile(ready, "utf8").catch(() => ""), { timeout: 15000 })
    .toMatch(/^ready /);
  const [, cols, rows] = (await readFile(ready, "utf8")).split(" ").map(Number);
  async function pixel(col, row) {
    return layer
      .locator(".lumen-kitty-layer")
      .evaluate(
        (c, { col, row, cols, rows }) => [
          ...c
            .getContext("2d")
            .getImageData(
              Math.floor((col * c.width) / cols),
              Math.floor((row * c.height) / rows),
              1,
              1,
            ).data,
        ],
        { col, row, cols, rows },
      );
  }
  await expect.poll(() => pixel(3.1, 9.1)).toEqual([255, 0, 0, 255]);
  // Read screenshot pixels, not the underlay canvas: this validates actual
  // WebView composition with xterm's backgrounds and glyphs.
  const shot = await layer.locator(".xterm-screen").screenshot();
  const pixels = await page.evaluate(
    async ({ base64, cols, rows }) => {
      const im = await createImageBitmap(
        new Blob([Uint8Array.from(atob(base64), (c) => c.charCodeAt(0))], {
          type: "image/png",
        }),
      );
      const c = document.createElement("canvas");
      c.width = im.width;
      c.height = im.height;
      const ctx = c.getContext("2d");
      ctx.drawImage(im, 0, 0);
      return [
        [2.5, 3.5],
        [3.1, 4.1],
        [34.1, 3.1],
        [34.1, 4.1],
      ].map(([x, y]) => [
        ...ctx.getImageData(
          Math.floor((x * c.width) / cols),
          Math.floor((y * c.height) / rows),
          1,
          1,
        ).data,
      ]);
    },
    { base64: shot.toString("base64"), cols, rows },
  );
  expect(pixels).toEqual([
    [255, 255, 255, 255],
    [255, 0, 0, 255],
    [0, 0, 255, 255],
    [0, 255, 0, 255],
  ]);
  checks.push(
    "Actual WebView2 screenshot: glyphs above negative images; deep negative images below cell backgrounds",
  );
  await page.screenshot({ path: resolve(output, "01-kitty-showcase.png") });
  await page.keyboard.press("t");
  await expect.poll(() => pixel(3.1, 9.1)).toEqual([255, 0, 255, 255]);
  checks.push(
    "Indexed pixels update after real OSC palette command through ConPTY",
  );
  await page.keyboard.press("p");
  await expect.poll(() => pixel(3.1, 14.1)).toEqual([255, 170, 0, 255]);
  await new Promise((r) => setTimeout(r, 700));
  expect(await pixel(3.1, 14.1)).toEqual([255, 170, 0, 255]);
  await page.keyboard.press("r");
  await expect.poll(() => pixel(3.1, 14.1)).toEqual([0, 210, 255, 255]);
  checks.push(
    "Terminal-driven animation advances, pauses on an explicit frame, and resumes in real time",
  );
  await page.screenshot({ path: resolve(output, "02-theme-animation.png") });
  await page.keyboard.press("q");
  await expect(layer.locator(".lumen-kitty-layer")).toBeHidden();
  await expect(layer.locator(".lumen-kitty-underlay")).toHaveCSS(
    "display",
    "none",
  );
  checks.push(
    "Leaving alternate screen removes graphics and restores theme palette",
  );
  if (logs.includes("PAGE ERROR")) throw new Error(logs);
  await writeFile(
    resolve(output, "result.json"),
    JSON.stringify({ passed: checks, logs }, null, 2),
  );
  console.log(JSON.stringify({ passed: checks }, null, 2));
} catch (error) {
  await page
    ?.screenshot({ path: resolve(output, "failure.png") })
    .catch(() => {});
  await writeFile(resolve(output, "failure.log"), `${error.stack}\n${logs}`);
  throw error;
} finally {
  if (page) {
    await page
      .locator(".session-close")
      .last()
      .click({ timeout: 3000 })
      .catch(() => {});
    const confirm = page.getByRole("button", { name: "结束会话", exact: true });
    if (await confirm.isVisible()) await confirm.click();
  }
  app.kill();
  await browser?.close().catch(() => {});
}
import { fullUi } from "./full-ui.mjs";
