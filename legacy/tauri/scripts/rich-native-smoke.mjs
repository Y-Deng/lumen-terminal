import { chromium, expect } from "@playwright/test";
import { spawn } from "node:child_process";
import { mkdir, writeFile } from "node:fs/promises";
import { resolve } from "node:path";
const output = resolve("native-test-results/rich");
await mkdir(output, { recursive: true });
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
      ...(!process.env.LUMEN_APP
        ? {
            LUMEN_NVIM:
              process.env.LUMEN_NVIM ||
              resolve("../../work/nvim-runtime/nvim-win64/bin/nvim.exe"),
          }
        : {}),
      WEBVIEW2_USER_DATA_FOLDER: resolve(output, "profile"),
      WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS:
        "--remote-debugging-port=9228 --remote-debugging-address=127.0.0.1",
    },
  },
);
let browser,
  page,
  logs = "",
  launchError;
const checks = [];
app.stdout.on("data", (data) => {
  logs += data;
});
app.stderr.on("data", (data) => {
  logs += data;
});
app.on("error", (error) => {
  launchError = error;
});
try {
  for (let i = 0; i < 80; i++) {
    if (launchError) throw launchError;
    if (app.exitCode !== null) throw new Error(`App exited: ${logs}`);
    try {
      if ((await fetch("http://127.0.0.1:9228/json/version")).ok) break;
    } catch {}
    await new Promise((resolve) => setTimeout(resolve, 500));
  }
  browser = await chromium.connectOverCDP("http://127.0.0.1:9228");
  page = browser.contexts()[0].pages()[0];
  await fullUi(page);
  page.on("pageerror", (error) => {
    logs += `\nPAGE ERROR: ${error.message}`;
  });
  page.on("console", (message) => {
    if (message.type() === "error")
      logs += `\nCONSOLE ERROR: ${message.text()}`;
  });
  await expect(page.locator(".session-item .running")).toHaveCount(1, {
    timeout: 20000,
  });
  async function shell(text) {
    await page
      .locator(".terminal-layer.focused:visible .xterm-helper-textarea")
      .focus();
    await page.keyboard.insertText(text);
    await page.keyboard.press("Enter");
  }
  await shell("Set-PSReadLineOption -HistorySaveStyle SaveNothing");
  await page.getByRole("button", { name: "原位编辑示例" }).click();
  await expect(page.locator(".session-item .running")).toHaveCount(2, {
    timeout: 20000,
  });
  const layer = page.locator(".terminal-layer.focused:visible");
  const math = layer.locator(".terminal-rich-item.rich-math");
  const firstMath = math.first();
  await expect(firstMath).toBeVisible({ timeout: 20000 });
  await expect(firstMath.locator(".katex")).toBeVisible();
  await expect(page.locator(".preview-pane")).toHaveCount(0);
  checks.push(
    "Real Neovim renders KaTeX inside the terminal, without a preview pane",
  );
  await page.screenshot({ path: resolve(output, "01-inline-formula.png") });
  async function keys(text) {
    await layer.locator(".xterm-helper-textarea").focus();
    await page.keyboard.type(text);
  }
  async function ex(text) {
    await layer.locator(".xterm-helper-textarea").focus();
    await page.keyboard.press("Escape");
    await page.keyboard.insertText(":" + text);
    await page.keyboard.press("Enter");
  }
  await ex("9");
  await keys("cc");
  await expect(firstMath).toBeHidden();
  await page.keyboard.insertText("E = mc^3");
  await page.keyboard.press("Escape");
  await expect(firstMath.locator("annotation")).toHaveText("E = mc^3", {
    timeout: 10000,
  });
  checks.push(
    "Real editing in Insert mode shows source; Escape replaces it with the updated formula",
  );
  await keys("u");
  await expect(firstMath.locator("annotation")).toContainText("\\frac", {
    timeout: 10000,
  });
  checks.push("Native Neovim undo restores the original formula");
  const oldRow = await firstMath.getAttribute("data-row");
  await ex("normal! 7Gzt");
  await expect(firstMath).toBeVisible();
  await expect(firstMath).not.toHaveAttribute("data-row", oldRow);
  checks.push("Inline formula anchor follows document scrolling");
  await ex("normal! 18Gzt");
  const img = layer.locator(".terminal-rich-item.rich-image img");
  await expect(img).toBeVisible({ timeout: 10000 });
  await expect.poll(() => img.evaluate((el) => el.naturalWidth)).toBe(800);
  await page.screenshot({ path: resolve(output, "02-inline-image.png") });
  checks.push(
    "A local Markdown image is decoded in the Neovim terminal viewport",
  );
  await ex("normal! gg");
  await ex("vsplit");
  await expect
    .poll(async () => layer.locator(".terminal-rich-item.rich-math").count())
    .toBeGreaterThanOrEqual(2);
  const columns = await layer
    .locator(".terminal-rich-item.rich-math")
    .evaluateAll((nodes) => nodes.map((node) => node.style.left));
  expect(new Set(columns).size).toBeGreaterThan(1);
  await page.screenshot({ path: resolve(output, "03-nvim-split.png") });
  checks.push(
    "Two real Neovim windows place formulas in separate grid columns",
  );
  await ex("only");
  await page.getByRole("button", { name: "显示或隐藏预览" }).click();
  await expect(firstMath).toBeVisible({ timeout: 10000 });
  checks.push("Rich anchors recover after terminal width changes");
  await page.getByRole("button", { name: "显示或隐藏预览" }).click();
  await ex("qa!");
  await expect(page.locator(".session-item")).toHaveCount(1, {
    timeout: 15000,
  });
  await expect(layer.locator(".terminal-rich-item")).toHaveCount(0);
  checks.push(
    "Quitting the direct Neovim session removes its pane and every overlay",
  );
  await page
    .getByRole("button", { name: "PowerShell 运行中", exact: true })
    .click();
  // Generate a deterministic local test image; the CLI then sends real IIP bytes through ConPTY.
  const png = await page.evaluate(() => {
    const canvas = document.createElement("canvas");
    canvas.width = 640;
    canvas.height = 240;
    const ctx = canvas.getContext("2d");
    ctx.fillStyle = "#182b24";
    ctx.fillRect(0, 0, 640, 240);
    ctx.fillStyle = "#b8dfba";
    ctx.font = "32px sans-serif";
    ctx.fillText("Lumen / inline image", 36, 70);
    ctx.strokeStyle = "#e9c38e";
    ctx.lineWidth = 5;
    ctx.beginPath();
    for (let x = 0; x < 560; x++) {
      const y = 165 - 42 * Math.sin(x / 60);
      if (x === 0) ctx.moveTo(40 + x, y);
      else ctx.lineTo(40 + x, y);
    }
    ctx.stroke();
    return canvas.toDataURL("image/png").split(",")[1];
  });
  const imagePath = resolve(output, "cli-image.png");
  await writeFile(imagePath, Buffer.from(png, "base64"));
  const cliPath = resolve(
    process.env.LUMEN_APP
      ? process.env.LUMEN_APP.replace(/[^/\\]+$/, "lumen-cli.exe")
      : "src-tauri/target/release/lumen-cli.exe",
  );
  await shell("Clear-Host");
  await shell(
    `& '${cliPath.replaceAll("'", "''")}' image '${imagePath.replaceAll("'", "''")}' --width 64`,
  );
  await expect(
    page.locator(".terminal-layer.focused:visible .xterm-image-layer-top"),
  ).toBeVisible({ timeout: 10000 });
  await page.screenshot({ path: resolve(output, "04-shell-inline-image.png") });
  checks.push(
    "lumen-cli sends a PNG through PowerShell/ConPTY to the inline terminal image layer",
  );
  if (logs.includes("PAGE ERROR:")) throw new Error(logs);
  console.log(JSON.stringify({ passed: checks }, null, 2));
  await writeFile(
    resolve(output, "result.json"),
    JSON.stringify({ passed: checks, logs }, null, 2),
  );
} catch (error) {
  if (page)
    await page
      .screenshot({ path: resolve(output, "failure.png") })
      .catch(() => {});
  await writeFile(
    resolve(output, "failure.log"),
    `${String(error)}\n${logs}\nPassed: ${checks.join("; ")}`,
  );
  throw error;
} finally {
  if (page) {
    for (
      let attempt = 0;
      attempt < 8 && (await page.locator(".session-close").count());
      attempt++
    ) {
      await page
        .locator(".session-close")
        .last()
        .click({ timeout: 2000 })
        .catch(() => {});
      const confirm = page.getByRole("button", {
        name: "结束会话",
        exact: true,
      });
      if (await confirm.isVisible()) await confirm.click();
      await new Promise((resolve) => setTimeout(resolve, 100));
    }
    await new Promise((resolve) => setTimeout(resolve, 400));
  }
  app.kill();
  if (browser) await browser.close().catch(() => {});
}
import { fullUi } from "./full-ui.mjs";
