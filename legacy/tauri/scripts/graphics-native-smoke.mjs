import { chromium, expect } from "@playwright/test";
import { spawn } from "node:child_process";
import { cp, mkdir, readFile, writeFile } from "node:fs/promises";
import { resolve, dirname } from "node:path";
import { randomUUID } from "node:crypto";
const output = resolve("native-test-results/graphics");
const runId = randomUUID();
const fixtures = resolve(output, "scenario/fixtures");
await mkdir(fixtures, { recursive: true });
await mkdir(resolve(output, "yazi-config"), { recursive: true });
await mkdir(resolve(output, "yazi-cache"), { recursive: true });
await writeFile(
  resolve(output, "yazi-config/yazi.toml"),
  `[preview]\ncache_dir = ${JSON.stringify(resolve(output, "yazi-cache"))}\n\n[[plugin.prepend_fetchers]]\nurl="local://*"\nrun="mime-ext.local"\nprio="high"\ngroup="mime"\n`,
);
// Official MIT-licensed MIME provider, pinned in work/yazi-runtime; the sandbox
// blocks MSYS file.exe's named-object directory, unrelated to graphics decoding.
await cp(
  resolve("../../work/yazi-runtime/mime-ext.yazi"),
  resolve(output, "yazi-config/plugins/mime-ext.yazi"),
  { recursive: true },
);
await writeFile(
  resolve(output, "yazi-config/init.lua"),
  "-- Isolated graphics QA configuration; no global settings changed.\n",
);
const appPath = resolve(
  process.env.LUMEN_APP || "src-tauri/target/release/lumen-terminal.exe",
);
const cli = resolve(dirname(appPath), "lumen-cli.exe");
const yazi = resolve(
  process.env.LUMEN_YAZI ||
    "../../work/yazi-runtime/yazi-x86_64-pc-windows-msvc/yazi.exe",
);
const ya = resolve(dirname(yazi), "ya.exe");
const app = spawn(appPath, [], {
  windowsHide: true,
  stdio: ["ignore", "pipe", "pipe"],
  env: {
    ...process.env,
    WEBVIEW2_USER_DATA_FOLDER: resolve(output, "profile"),
    WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS:
      "--remote-debugging-port=9229 --remote-debugging-address=127.0.0.1",
  },
});
let browser,
  page,
  logs = "",
  launchError;
const checks = [];
app.on("error", (e) => (launchError = e));
app.stdout.on("data", (d) => (logs += d));
app.stderr.on("data", (d) => (logs += d));
const quote = (s) => "'" + s.replaceAll("'", "''") + "'";
try {
  for (let i = 0; i < 80; i++) {
    if (launchError) throw launchError;
    if (app.exitCode !== null) throw new Error(logs);
    try {
      if ((await fetch("http://127.0.0.1:9229/json/version")).ok) break;
    } catch {}
    await new Promise((r) => setTimeout(r, 500));
  }
  browser = await chromium.connectOverCDP("http://127.0.0.1:9229");
  page = browser.contexts()[0].pages()[0];
  await fullUi(page);
  page.on("pageerror", (e) => (logs += `\nPAGE ERROR: ${e.message}`));
  page.on("console", (m) => {
    if (m.type() === "error") logs += `\nCONSOLE ERROR: ${m.text()}`;
  });
  await expect(page.locator(".session-item .running")).toHaveCount(1, {
    timeout: 20000,
  });
  const layer = page.locator(".terminal-layer.focused:visible");
  async function shell(text) {
    await layer.locator(".xterm-helper-textarea").focus();
    await page.keyboard.insertText(text);
    await page.keyboard.press("Enter");
  }
  async function completed(path) {
    await expect
      .poll(async () => readFile(path, "utf8").catch(() => ""), {
        timeout: 30000,
      })
      .toBe("done");
  }
  const completion = (path) =>
    `; [IO.File]::WriteAllText(${quote(path)}, 'done')`;
  async function ink(selector) {
    return layer.locator(selector).evaluateAll((nodes) =>
      nodes.reduce((count, c) => {
        if (!c.width || !c.height) return count;
        const data = c
          .getContext("2d")
          ?.getImageData(0, 0, c.width, c.height).data;
        if (!data) return count;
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
  const png = await page.evaluate(() => {
    const c = document.createElement("canvas");
    c.width = 640;
    c.height = 240;
    const ctx = c.getContext("2d");
    ctx.fillStyle = "#244960";
    ctx.fillRect(0, 0, 640, 240);
    ctx.fillStyle = "#eebc73";
    ctx.font = "32px sans-serif";
    ctx.fillText("Lumen / Kitty + SIXEL", 32, 65);
    ctx.fillStyle = "#f27777";
    ctx.fillRect(32, 110, 160, 90);
    ctx.fillStyle = "#81dba9";
    ctx.fillRect(220, 110, 160, 90);
    ctx.fillStyle = "#729deb";
    ctx.fillRect(408, 110, 160, 90);
    return c.toDataURL().split(",")[1];
  });
  const pngPath = resolve(fixtures, "01-image.png");
  await writeFile(pngPath, Buffer.from(png, "base64"));
  await writeFile(
    resolve(fixtures, "02-text.txt"),
    "Text preview: no stale graphics should remain.\n",
  );
  await shell("Set-PSReadLineOption -HistorySaveStyle SaveNothing");
  for (const protocol of ["kitty", "sixel"]) {
    await shell("Clear-Host");
    await shell(
      `& ${quote(cli)} image ${quote(pngPath)} --protocol ${protocol} --width 64`,
    );
    await expect
      .poll(
        () =>
          ink(
            protocol === "kitty"
              ? ".lumen-kitty-layer"
              : ".xterm-image-layer-top",
          ),
        { timeout: 15000 },
      )
      .toBeGreaterThan(1000);
    await page.screenshot({ path: resolve(output, `01-cli-${protocol}.png`) });
    checks.push(
      `Real CLI ${protocol} output decoded into colored pixels via ConPTY`,
    );
  }
  // A 1 MiB direct transfer exercises the 256 KiB in-flight ACK boundary.
  const raw = Buffer.alloc(512 * 512 * 3);
  for (let i = 0; i < raw.length; i += 3) {
    raw[i] = 70;
    raw[i + 1] = 180;
    raw[i + 2] = 100;
  }
  const encoded = raw.toString("base64");
  let packet = "";
  for (let i = 0; i < encoded.length; i += 4096)
    packet += `\x1b_G${i ? "" : "a=T,q=2,i=700,f=24,s=512,v=512,c=30,r=12,C=1,"}m=${i + 4096 < encoded.length ? 1 : 0};${encoded.slice(i, i + 4096)}\x1b\\`;
  const packetPath = resolve(output, "large.kgp");
  await writeFile(packetPath, packet);
  await shell("Clear-Host");
  await shell(`[Console]::Write([IO.File]::ReadAllText(${quote(packetPath)}))`);
  await expect
    .poll(() => ink(".lumen-kitty-layer"), { timeout: 15000 })
    .toBeGreaterThan(1000);
  checks.push(
    "1 MiB chunked Kitty upload completes through real PTY backpressure",
  );
  // The path is transmitted in APC; only the desktop backend reads the pixels.
  const nativeRead = await page.evaluate(async (path) => {
    try {
      const value = await window.__TAURI_INTERNALS__.invoke(
        "read_graphics_resource",
        { path, medium: "f", offset: 0, size: 0 },
      );
      return {
        type: Object.prototype.toString.call(value),
        length: value.byteLength ?? value.length,
        first: [...new Uint8Array(value)].slice(0, 8),
      };
    } catch (error) {
      return { error: String(error) };
    }
  }, pngPath);
  logs += `\nFILE IPC: ${JSON.stringify(nativeRead)}`;
  await shell("Clear-Host");
  const filePacket = `\x1b_Ga=T,q=2,t=f,f=100,i=701,c=40,C=1;${Buffer.from(pngPath).toString("base64")}\x1b\\`;
  const filePacketPath = resolve(output, "file.kgp");
  await writeFile(filePacketPath, filePacket);
  await shell(
    `[Console]::Write([IO.File]::ReadAllText(${quote(filePacketPath)}))`,
  );
  await expect
    .poll(() => ink(".lumen-kitty-layer"), { timeout: 15000 })
    .toBeGreaterThan(1000);
  checks.push(
    "Kitty t=f loads an explicit local PNG through bounded native IPC",
  );
  await shell(
    `$env:YAZI_FILE_ONE='C:/Program Files/Git/usr/bin/file.exe'; $env:YAZI_CONFIG_HOME=${quote(resolve(output, "yazi-config"))}; $env:YAZI_CACHE_HOME=${quote(resolve(output, "yazi-cache"))}`,
  );
  for (const protocol of ["sixel", "kitty"]) {
    await shell("Clear-Host");
    // Process-local environment selects both Yazi adapters; no user config changes.
    await shell(
      protocol === "kitty"
        ? "$env:TERM='xterm-kitty'; $env:TERM_PROGRAM='kitty'; $env:KITTY_WINDOW_ID='1'"
        : "$env:TERM='xterm-256color'; $env:TERM_PROGRAM='Lumen'; Remove-Item Env:KITTY_WINDOW_ID -ErrorAction SilentlyContinue",
    );
    const envPath = resolve(output, `yazi-${protocol}-env.txt`);
    const probeDone = resolve(output, `${runId}-${protocol}-probe.done`);
    await shell(
      `& ${quote(ya)} env | Out-File -Encoding utf8 ${quote(envPath)}` +
        completion(probeDone),
    );
    // Out-File is nonempty before ya finishes probing, and previous runs leave
    // the report behind. Wait for a unique shell completion marker instead of
    // sending the next command while ya still owns the terminal input stream.
    await completed(probeDone);
    expect((await readFile(envPath, "utf8")).length).toBeGreaterThan(200);
    const yaziDone = resolve(output, `${runId}-${protocol}-exit.done`);
    await shell(`& ${quote(yazi)} ${quote(pngPath)}` + completion(yaziDone));
    const selector =
      protocol === "kitty" ? ".lumen-kitty-layer" : ".xterm-image-layer-top";
    await expect
      .poll(() => ink(selector), { timeout: 20000 })
      .toBeGreaterThan(1000);
    if (protocol === "kitty")
      await expect
        .poll(async () =>
          Number(
            await layer
              .locator(".lumen-kitty-layer")
              .getAttribute("data-tiles"),
          ),
        )
        .toBeGreaterThan(0);
    await page.screenshot({ path: resolve(output, `02-yazi-${protocol}.png`) });
    checks.push(`Real Yazi 26.9.1 previews PNG with ${protocol}`);
    await layer.locator(".xterm-helper-textarea").focus();
    await page.keyboard.press("j");
    await expect.poll(() => ink(selector), { timeout: 15000 }).toBe(0);
    checks.push(`Yazi ${protocol} removes image when selecting a text file`);
    await page.keyboard.press("k");
    await expect
      .poll(() => ink(selector), { timeout: 15000 })
      .toBeGreaterThan(1000);
    await page.keyboard.press("q");
    await expect.poll(() => ink(selector), { timeout: 10000 }).toBe(0);
    await completed(yaziDone);
  }
  // Failed exits retain diagnostics. Still clear graphics after every queued
  // output completion, including packets arriving after the exit event.
  for (const [index, protocol] of ["kitty", "sixel"].entries()) {
    if (index) {
      await page.getByRole("button", { name: "新建终端", exact: true }).click();
      await page
        .locator(".profile-menu")
        .getByRole("button", { name: /PowerShell/ })
        .click();
      await expect(page.locator(".session-item .running")).toHaveCount(1, {
        timeout: 15000,
      });
      await shell("Set-PSReadLineOption -HistorySaveStyle SaveNothing");
    }
    await shell("Clear-Host");
    await shell(
      `& ${quote(cli)} image ${quote(pngPath)} --protocol ${protocol} --width 64`,
    );
    const selector =
      ".lumen-kitty-layer, .lumen-kitty-underlay, .xterm-image-layer-top";
    await expect
      .poll(() => ink(selector), { timeout: 15000 })
      .toBeGreaterThan(1000);
    await shell("exit 7");
    await expect(page.locator(".session-item .exited")).toHaveCount(index + 1, {
      timeout: 15000,
    });
    await expect.poll(() => ink(selector), { timeout: 10000 }).toBe(0);
    checks.push(
      `Nonzero Shell EOF clears ${protocol} pixels while the diagnostic pane stays visible`,
    );
  }
  if (logs.includes("PAGE ERROR:")) throw new Error(logs);
  await writeFile(
    resolve(output, "result.json"),
    JSON.stringify({ passed: checks, logs }, null, 2),
  );
  console.log(JSON.stringify({ passed: checks }, null, 2));
} catch (error) {
  if (page)
    await page
      .screenshot({ path: resolve(output, "failure.png") })
      .catch(() => {});
  await writeFile(
    resolve(output, "failure.log"),
    `${error.stack}\n${logs}\n${checks.join("\n")}`,
  );
  throw error;
} finally {
  if (page) {
    for (
      let i = 0;
      i < 8 && (await page.locator(".session-close").count());
      i++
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
    }
  }
  app.kill();
  if (browser) await browser.close().catch(() => {});
}
import { fullUi } from "./full-ui.mjs";
