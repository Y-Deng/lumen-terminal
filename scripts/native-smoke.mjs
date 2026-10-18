// Real packaged WebView + ConPTY test. Debugging is enabled for this process only.
import { chromium, expect } from "@playwright/test";
import { spawn } from "node:child_process";
import { mkdir, writeFile } from "node:fs/promises";
import { resolve } from "node:path";
const output = resolve("native-test-results");
await mkdir(output, { recursive: true });
const app = spawn(
  resolve(
    process.env.LUMEN_APP || "src-tauri/target/release/lumen-terminal.exe",
  ),
  [],
  {
    windowsHide: true,
    env: {
      ...process.env,
      WEBVIEW2_USER_DATA_FOLDER: resolve(output, "webview-profile"),
      WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS:
        "--remote-debugging-port=9227 --remote-debugging-address=127.0.0.1",
    },
    stdio: ["ignore", "pipe", "pipe"],
  },
);
let logs = "",
  launchError;
app.stdout.on("data", (data) => {
  logs += data;
});
app.stderr.on("data", (data) => {
  logs += data;
});
app.on("error", (error) => {
  launchError = error;
});
let browser, page;
const checks = [];
try {
  for (let i = 0; i < 80; i++) {
    if (launchError) throw launchError;
    if (app.exitCode !== null)
      throw new Error(`Application exited with ${app.exitCode}: ${logs}`);
    try {
      const response = await fetch("http://127.0.0.1:9227/json/version");
      if (response.ok) break;
    } catch {}
    await new Promise((resolve) => setTimeout(resolve, 500));
  }
  browser = await chromium.connectOverCDP("http://127.0.0.1:9227");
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
  checks.push("Packaged WebView started; PowerShell profile is running");
  async function command(text) {
    const input = page.locator(
      ".terminal-layer.focused:visible .xterm-helper-textarea",
    );
    await input.focus();
    await page.keyboard.insertText(text);
    await page.keyboard.press("Enter");
  }
  async function selectOutput(text) {
    await expect(async () => {
      await page.getByRole("button", { name: "搜索终端", exact: true }).click();
      await page.getByRole("textbox", { name: "终端搜索文本" }).fill(text);
      await page.getByRole("textbox", { name: "终端搜索文本" }).press("Enter");
      await page.getByRole("button", { name: "预览所选", exact: true }).click();
      await page.getByRole("button", { name: "关闭搜索", exact: true }).click();
      await expect(page.locator(".markdown-body")).toContainText(text, {
        timeout: 1000,
      });
    }).toPass({ timeout: 15000, intervals: [500, 1000] });
  }
  // Do not write smoke-test commands to the user's persistent PowerShell history.
  await command("Set-PSReadLineOption -HistorySaveStyle SaveNothing");
  await command("[Console]::WriteLine(('LUMEN_'+'NATIVE_'+[string](21*2)))");
  await selectOutput("LUMEN_NATIVE_42");
  checks.push(
    "PowerShell keyboard input -> ConPTY -> byte channel -> xterm -> selected preview",
  );
  await command(
    "[Console]::WriteLine(([string][char]0x4e2d)+([string][char]0x6587)+'_OK')",
  );
  await selectOutput("中文_OK");
  checks.push("Chinese UTF-8 output survives end-to-end");
  const splitter = page.getByRole("separator");
  await splitter.focus();
  await page.keyboard.press("ArrowLeft");
  await command("[Console]::WriteLine(('RESIZE_'+'OK'))");
  await selectOutput("RESIZE_OK");
  checks.push("PTY remains interactive after pane resize");
  await page.getByRole("button", { name: "新建终端", exact: true }).click();
  await page
    .locator(".profile-menu")
    .getByRole("button", { name: /Command Prompt/ })
    .click();
  await expect(page.locator(".session-item .running")).toHaveCount(2, {
    timeout: 15000,
  });
  await command('set "A=LUMEN"');
  await command('set "B=CMD"');
  await command("echo %A%_%B%");
  await selectOutput("LUMEN_CMD");
  checks.push(
    "Second independent CMD session accepts input and renders output",
  );
  await command("exit");
  await expect(page.locator(".session-item")).toHaveCount(1, {
    timeout: 15000,
  });
  await expect(page.locator(".session-item .exited")).toHaveCount(0);
  checks.push(
    "Successful CMD exit automatically removes its pane without hanging",
  );
  await expect(page.locator(".session-item")).toHaveCount(1);
  await command("Clear-Host");
  await command("Write-Host 'Lumen terminal ready.' -ForegroundColor Green");
  await selectOutput("Lumen terminal ready.");
  await page.getByRole("button", { name: "欢迎使用" }).click();
  const dismiss = page.getByRole("button", { name: "关闭通知" });
  if (await dismiss.isVisible()) await dismiss.click();
  await page.screenshot({ path: resolve(output, "desktop.png") });
  await page.getByRole("button", { name: /关闭 PowerShell/ }).click();
  await page.getByRole("button", { name: "结束会话", exact: true }).click();
  await expect(page.locator(".session-item")).toHaveCount(0);
  checks.push("Explicit close removes active session");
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
  app.kill();
  if (browser) await browser.close().catch(() => {});
}
import { fullUi } from "./full-ui.mjs";
