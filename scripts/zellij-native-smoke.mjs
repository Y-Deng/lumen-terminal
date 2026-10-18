import { chromium, expect } from "@playwright/test";
import { spawn, execFileSync } from "node:child_process";
import { mkdir, writeFile, readFile, copyFile, stat } from "node:fs/promises";
import { resolve, dirname } from "node:path";
import { randomUUID } from "node:crypto";
import { kittyPacketIntegrity } from "./graphics-trace.mjs";
const kittyOnly = process.env.LUMEN_DISABLE_SIXEL === "1";
const output = resolve(
  process.env.LUMEN_ZELLIJ_RESULTS ||
    `native-test-results/${kittyOnly ? "zellij-kitty-only" : "zellij"}`,
);
await mkdir(output, { recursive: true });
const run = resolve(output, randomUUID());
await mkdir(run);
for (const d of ["temp", "data", "config"]) await mkdir(resolve(run, d));
const env = {
  ...process.env,
  TEMP: resolve(run, "temp"),
  TMP: resolve(run, "temp"),
};
const zellij = resolve(process.env.LUMEN_ZELLIJ || "runtime/zellij/zellij.exe");
const version = execFileSync(zellij, ["--version"], {
  env,
  encoding: "utf8",
  windowsHide: true,
}).trim();
const appPath = resolve(
  process.env.LUMEN_APP || "src-tauri/target/release/lumen-terminal.exe",
);
const cli = resolve(dirname(appPath), "lumen-cli.exe");
const png = resolve(
  "native-test-results/graphics/scenario/fixtures/01-image.png",
);
const config = resolve(run, "config/config.kdl");
await writeFile(
  config,
  `show_startup_tips false\nshow_release_notes false\nsession_serialization false\nsupport_kitty_graphics_protocol true\nsupport_kitty_keyboard_protocol false\nmouse_mode false\ndefault_mode "locked"\n`,
);
const app = spawn(appPath, [], {
  windowsHide: true,
  stdio: ["ignore", "pipe", "pipe"],
  env: {
    ...env,
    WEBVIEW2_USER_DATA_FOLDER: resolve(run, "profile"),
    WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS:
      "--remote-debugging-port=9230 --remote-debugging-address=127.0.0.1",
  },
});
let logs = "",
  page,
  browser,
  session;
app.stdout.on("data", (d) => (logs += d));
app.stderr.on("data", (d) => (logs += d));
const checks = [];
const failures = [];
let runtimeResolution = { checked: false };
const quote = (s) => "'" + s.replaceAll("'", "''") + "'";
const action = (...args) =>
  execFileSync(zellij, ["--session", session, "action", ...args], {
    env,
    encoding: "utf8",
    windowsHide: true,
    timeout: 12000,
  });
try {
  for (let i = 0; i < 80; i++) {
    try {
      if ((await fetch("http://127.0.0.1:9230/json/version")).ok) break;
    } catch {}
    await new Promise((r) => setTimeout(r, 250));
  }
  browser = await chromium.connectOverCDP("http://127.0.0.1:9230");
  page = browser.contexts()[0].pages()[0];
  page.on("pageerror", (e) => (logs += `\nPAGE ERROR: ${e.message}`));
  await expect(page.locator(".session-item .running")).toHaveCount(1, {
    timeout: 15000,
  });
  // Test-process-only protocol trace, bounded and never enabled in production.
  await page.evaluate(() => {
    window.lumenTrace = [];
    for (const [id, callback] of window.__TAURI_INTERNALS__.callbacks) {
      window.__TAURI_INTERNALS__.callbacks.set(id, (raw) => {
        if (
          raw?.message instanceof ArrayBuffer &&
          window.lumenTrace.length < 10000
        )
          window.lumenTrace.push({
            channel: id,
            index: raw.index,
            output: new TextDecoder().decode(raw.message),
          });
        return callback(raw);
      });
    }
    const fetch = window.fetch;
    window.fetch = async function (url, options) {
      if (String(url).includes("write_session")) {
        const input = JSON.parse(options.body).data;
        if (input?.includes("\x1b"))
          window.lumenTrace.push({ input: input.slice(0, 300) });
      }
      const result = await fetch.call(this, url, options);
      return result;
    };
  });
  await expect(page.locator(".session-item .running")).toHaveCount(1, {
    timeout: 15000,
  });
  const layer = page.locator(".terminal-layer:visible");
  async function shell(s) {
    await layer.locator(".xterm-helper-textarea").focus();
    await page.keyboard.insertText(s);
    await page.keyboard.press("Enter");
  }
  async function ink() {
    return layer
      .locator(
        ".lumen-kitty-layer,.lumen-kitty-underlay,.xterm-image-layer-top",
      )
      .evaluateAll((nodes) =>
        nodes.reduce((sum, c) => {
          if (!c.width || !c.height) return sum;
          const d = c
            .getContext("2d")
            .getImageData(0, 0, c.width, c.height).data;
          for (let i = 0; i < d.length; i += 4)
            if (
              d[i + 3] > 100 &&
              Math.max(d[i], d[i + 1], d[i + 2]) -
                Math.min(d[i], d[i + 1], d[i + 2]) >
                40
            )
              sum++;
          return sum;
        }, 0),
      );
  }
  async function bounds() {
    return layer
      .locator(
        ".lumen-kitty-layer,.lumen-kitty-underlay,.xterm-image-layer-top",
      )
      .evaluateAll((nodes) => {
        let minX = Infinity,
          minY = Infinity,
          maxX = -1,
          maxY = -1,
          count = 0;
        for (const canvas of nodes) {
          if (!canvas.width || !canvas.height) continue;
          const data = canvas
            .getContext("2d")
            .getImageData(0, 0, canvas.width, canvas.height).data;
          const scaleX =
              (parseFloat(canvas.style.width) || canvas.clientWidth) /
              canvas.width,
            scaleY =
              (parseFloat(canvas.style.height) || canvas.clientHeight) /
              canvas.height;
          for (let i = 0; i < data.length; i += 4) {
            if (
              data[i + 3] <= 100 ||
              Math.max(data[i], data[i + 1], data[i + 2]) -
                Math.min(data[i], data[i + 1], data[i + 2]) <=
                40
            )
              continue;
            const x = ((i / 4) % canvas.width) * scaleX,
              y = Math.floor(i / 4 / canvas.width) * scaleY;
            minX = Math.min(minX, x);
            maxX = Math.max(maxX, x);
            minY = Math.min(minY, y);
            maxY = Math.max(maxY, y);
            count++;
          }
        }
        return { minX, minY, maxX, maxY, count };
      });
  }
  async function withinLeftPane() {
    const box = await layer.locator(".xterm-screen").boundingBox();
    expect((await bounds()).maxX).toBeLessThan(box.width / 2);
  }
  await shell("Set-PSReadLineOption -HistorySaveStyle SaveNothing");
  await shell(`$env:TEMP=${quote(env.TEMP)}; $env:TMP=${quote(env.TMP)}`);
  const bundledZellij = resolve(dirname(appPath), "zellij/zellij.exe");
  if (await stat(bundledZellij).catch(() => false)) {
    // Do this BEFORE any test-specific PATH changes: verify the shipped shell
    // chooses the bundled variant, not an unrelated installed Zellij.
    const resolutionFile = resolve(run, "runtime-resolution.json");
    await shell(
      `@{path=(Get-Command zellij).Source; version=(zellij --version)} | ConvertTo-Json | Set-Content -Encoding utf8 ${quote(resolutionFile)}`,
    );
    await expect
      .poll(async () => {
        try {
          runtimeResolution = {
            checked: true,
            ...JSON.parse(
              (await readFile(resolutionFile, "utf8")).replace(/^\uFEFF/, ""),
            ),
          };
          return runtimeResolution.path?.toLowerCase();
        } catch {
          return "";
        }
      })
      .toBe(bundledZellij.toLowerCase());
    expect(runtimeResolution.version).toBe("zellij 0.45.1");
  } else {
    await shell(`$env:PATH=${quote(dirname(zellij) + ";")} + $env:PATH`);
  }
  for (const protocol of (
    process.env.LUMEN_ZELLIJ_PROTOCOLS || (kittyOnly ? "kitty" : "sixel,kitty")
  ).split(",")) {
    session = `lumen-qa-${protocol}-${randomUUID().slice(0, 8)}`;
    const event = resolve(run, `${protocol}.event`),
      layout = resolve(run, `${protocol}.kdl`),
      done = resolve(run, `${protocol}.done`);
    const geometry = async () => {
      let value;
      await expect
        .poll(async () => {
          try {
            value = JSON.parse(
              await readFile(event + `.${protocol}.geometry.json`, "utf8"),
            );
            return Number.isFinite(value.cols) && Number.isFinite(value.rows);
          } catch {
            return false;
          }
        })
        .toBe(true);
      return value;
    };
    // Control: the exact same producer must render through Lumen's outer
    // ConPTY before testing the additional Zellij/inner-ConPTY path.
    await shell(
      "& " +
        [
          process.execPath,
          resolve("scripts/zellij-image-producer.mjs"),
          protocol,
          cli,
          png,
          event,
        ]
          .map(quote)
          .join(" "),
    );
    await expect.poll(ink, { timeout: 15000 }).toBeGreaterThan(1000);
    checks.push(`${protocol}: identical producer renders directly in Lumen`);
    await page.keyboard.press("q");
    await shell("Clear-Host");
    await expect.poll(ink, { timeout: 10000 }).toBe(0);
    await page.evaluate(() => {
      window.lumenTrace = [];
    });
    // Start through a real shell, as normal Windows TUI use does. A directly
    // spawned Node child does not enable VT processing on a fresh console.
    const pane = (kind, focus) =>
      `pane name=${JSON.stringify(kind)} focus=${focus} command="powershell.exe" {args ${["-NoLogo", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", resolve("scripts/zellij-pane.ps1"), process.execPath, resolve("scripts/zellij-image-producer.mjs"), kind, cli, png, event].map(JSON.stringify).join(" ")};}\n`;
    await writeFile(
      layout,
      `layout {\n pane split_direction="vertical" {\n${pane(protocol, true)}${pane("blank", false)}\n}\n}\n`,
    );
    try {
      await writeFile(event, "");
      await shell(
        `& ${quote(zellij)} --debug --config ${quote(config)} --data-dir ${quote(resolve(run, "data"))} --session ${quote(session)} --new-session-with-layout ${quote(layout)}; [IO.File]::WriteAllText(${quote(done)},'done')`,
      );
      await expect
        .poll(() => readFile(event, "utf8").catch(() => ""), { timeout: 15000 })
        .toBe("displayed");
      action("write-chars", "r");
      await expect.poll(ink, { timeout: 20000 }).toBeGreaterThan(1000);
      await page.screenshot({
        path: resolve(output, `01-${protocol}-split.png`),
      });
      checks.push(
        `${version}: real CLI ${protocol} image displayed in a split pane`,
      );
      await withinLeftPane();
      checks.push(`${protocol}: image is clipped outside the adjacent pane`);
      const initialGeometry = await geometry();
      action("resize", "decrease", "right");
      await expect
        .poll(async () => (await geometry()).cols)
        .toBeLessThan(initialGeometry.cols);
      await expect.poll(ink, { timeout: 15000 }).toBeGreaterThan(1000);
      await page.screenshot({
        path: resolve(output, `02-${protocol}-resize.png`),
      });
      checks.push(`${protocol}: image survives pane resize/redraw`);
      await withinLeftPane();
      const resizedGeometry = await geometry();
      action("toggle-fullscreen");
      await expect
        .poll(async () => (await geometry()).cols)
        .toBeGreaterThan(resizedGeometry.cols);
      await expect.poll(ink, { timeout: 15000 }).toBeGreaterThan(1000);
      action("toggle-fullscreen");
      await expect
        .poll(async () => (await geometry()).cols)
        .toBe(resizedGeometry.cols);
      await expect.poll(ink, { timeout: 15000 }).toBeGreaterThan(1000);
      await withinLeftPane();
      checks.push(
        `${protocol}: fullscreen zoom and restore preserve pane clipping`,
      );
      await page.getByRole("button", { name: "放大字体", exact: true }).click();
      // A one-pixel font change can round to the same cell width at 1x DPI.
      await page.getByRole("button", { name: "放大字体", exact: true }).click();
      await expect
        .poll(async () => (await geometry()).cols)
        .toBeLessThan(resizedGeometry.cols);
      await expect.poll(ink, { timeout: 15000 }).toBeGreaterThan(1000);
      await page.getByRole("button", { name: "缩小字体", exact: true }).click();
      await page.getByRole("button", { name: "缩小字体", exact: true }).click();
      await expect
        .poll(async () => (await geometry()).cols)
        .toBe(resizedGeometry.cols);
      await expect.poll(ink, { timeout: 15000 }).toBeGreaterThan(1000);
      await withinLeftPane();
      checks.push(`${protocol}: terminal font zoom and restore retain image`);
      const beforeScroll = await bounds();
      action("write-chars", "s");
      await expect
        .poll(() => readFile(event, "utf8").catch(() => ""), { timeout: 10000 })
        .toBe("scrolled");
      await expect.poll(ink, { timeout: 15000 }).toBeGreaterThan(100);
      await expect
        .poll(async () => (await bounds()).minY, { timeout: 15000 })
        .toBeLessThan(beforeScroll.minY);
      await withinLeftPane();
      await page.screenshot({
        path: resolve(output, `03-${protocol}-scroll.png`),
      });
      checks.push(
        `${protocol}: image remains visible after terminal scrolling`,
      );
      const scrolledBounds = await bounds();
      action("scroll-up");
      await expect
        .poll(async () => (await bounds()).minY)
        .toBeGreaterThan(scrolledBounds.minY);
      action("scroll-down");
      await expect
        .poll(async () => (await bounds()).minY)
        .toBe(scrolledBounds.minY);
      checks.push(
        `${protocol}: Zellij scrollback moves and restores image position`,
      );
      action("write-chars", "c");
      await expect.poll(ink, { timeout: 15000 }).toBe(0);
      action("write-chars", "r");
      await expect.poll(ink, { timeout: 15000 }).toBeGreaterThan(1000);
      if (protocol === "kitty") {
        // Exercise Windows' 50ms size poll against real large render frames.
        // Confirm actual blank/redraw transitions, then validate ordered bytes.
        for (let repeat = 0; repeat < 12; repeat++) {
          action("write-chars", "c");
          await expect.poll(ink, { timeout: 15000 }).toBe(0);
          action("write-chars", "r");
          await expect.poll(ink, { timeout: 15000 }).toBeGreaterThan(1000);
        }
        const integrity = kittyPacketIntegrity(
          await page.evaluate(() => window.lumenTrace),
        );
        await writeFile(
          resolve(output, "kitty-packet-integrity.json"),
          JSON.stringify(integrity, null, 2),
        );
        expect(integrity.packets).toBeGreaterThan(200);
        expect(integrity.errors).toEqual([]);
        checks.push(
          "kitty: 12 clear/redraw cycles preserve APC byte integrity during Windows size polling",
        );
      }
      action("close-pane");
      await expect.poll(ink, { timeout: 15000 }).toBe(0);
      checks.push(
        `${protocol}: explicit clear, redraw and pane close leave no graphics`,
      );
      // Exit cleanup must be tested with a live image, not an already empty screen.
      action("write-chars", protocol === "kitty" ? "k" : "x");
      await expect.poll(ink, { timeout: 15000 }).toBeGreaterThan(1000);
      const innerPath = resolve(run, "temp/zellij/zellij-log/zellij-0.log");
      await copyFile(innerPath, resolve(output, `${protocol}-inner-pty.log`));
      await writeFile(
        resolve(output, `${protocol}-protocol-trace.json`),
        JSON.stringify(await page.evaluate(() => window.lumenTrace), null, 2),
      );
    } catch (error) {
      const trace = await page.evaluate(() => window.lumenTrace);
      const sent = await readFile(event + ".sent.bin").catch(() =>
        Buffer.alloc(0),
      );
      const innerPath = resolve(run, "temp/zellij/zellij-log/zellij-0.log");
      const inner = await readFile(innerPath, "utf8").catch(() => "");
      await copyFile(
        innerPath,
        resolve(output, `${protocol}-inner-pty.log`),
      ).catch(() => {});
      await writeFile(
        resolve(output, `${protocol}-protocol-trace.json`),
        JSON.stringify(trace, null, 2),
      );
      await page.screenshot({
        path: resolve(output, `${protocol}-failure.png`),
      });
      failures.push({
        protocol,
        message: error.message,
        sentBytes: sent.length,
        sentKitty: sent.includes(Buffer.from("\x1b_G")),
        sentSixel: /\x1bP[0-9;]*q/.test(sent.toString()),
        innerPtyBytes: Buffer.byteLength(inner),
        innerKitty: inner.includes("\x1b_G"),
        innerSixel: /\x1bP[0-9;]*q/.test(inner),
        outerKittyQuery: trace.some((x) => x.output?.includes("a=q,i=31")),
        outerKittyOK: trace.some((x) => x.input?.includes("i=31;OK")),
      });
    } finally {
      execFileSync(zellij, ["kill-session", session], {
        env,
        windowsHide: true,
        timeout: 12000,
      });
      session = undefined;
      await expect
        .poll(() => readFile(done, "utf8").catch(() => ""), { timeout: 15000 })
        .toBe("done");
      await expect.poll(ink, { timeout: 15000 }).toBe(0);
      checks.push(
        `${protocol}: session exit restores shell without stale graphics`,
      );
    }
    if (failures.length) break;
  }
  if (!failures.length)
    // Capability-only mode disables the actual SIXEL handler and advertisement.
    // Yazi's real probe chooses KgpOld; default dual-protocol mode selects SIXEL.
    for (const protocol of [kittyOnly ? "kitty" : "sixel"]) {
      session = `lumen-yazi-${protocol}-${randomUUID().slice(0, 8)}`;
      const layout = resolve(run, `yazi-${protocol}.kdl`),
        done = resolve(run, `yazi-${protocol}.done`);
      await page.evaluate(() => {
        window.lumenTrace = [];
      });
      const fixtures = resolve(run, `yazi-${protocol}-fixtures`);
      await mkdir(fixtures);
      await copyFile(png, resolve(fixtures, "01-image.png"));
      await writeFile(
        resolve(fixtures, "02-text.txt"),
        "No image preview on this text file.",
      );
      for (let index = 3; index <= 45; index++)
        await copyFile(
          png,
          resolve(fixtures, `${String(index).padStart(2, "0")}-scroll.png`),
        );
      const args = [
        "-NoLogo",
        "-NoProfile",
        "-ExecutionPolicy",
        "Bypass",
        "-File",
        resolve("scripts/zellij-yazi-pane.ps1"),
        resolve(
          process.env.LUMEN_YAZI ||
            "../../work/yazi-runtime/yazi-x86_64-pc-windows-msvc/yazi.exe",
        ),
        resolve(fixtures, "01-image.png"),
        protocol,
        resolve("native-test-results/graphics/yazi-config"),
        resolve("native-test-results/graphics/yazi-cache"),
        resolve(output, `yazi-${protocol}-env.txt`),
      ];
      await writeFile(
        layout,
        `layout {\n pane split_direction="vertical" {\n pane focus=true command="powershell.exe" { args ${args.map(JSON.stringify).join(" ")}; }\n pane command="powershell.exe" { args "-NoLogo" "-NoProfile" "-NoExit"; }\n }\n}\n`,
      );
      try {
        await shell(
          `& ${quote(zellij)} --debug --config ${quote(config)} --data-dir ${quote(resolve(run, "data"))} --session ${quote(session)} --new-session-with-layout ${quote(layout)}; [IO.File]::WriteAllText(${quote(done)},'done')`,
        );
        const selector =
          protocol === "kitty"
            ? ".lumen-kitty-layer,.lumen-kitty-underlay"
            : ".xterm-image-layer-top";
        await expect
          .poll(
            async () =>
              layer.locator(selector).evaluateAll((nodes) =>
                nodes.reduce((count, c) => {
                  if (!c.width || !c.height) return count;
                  const d = c
                    .getContext("2d")
                    .getImageData(0, 0, c.width, c.height).data;
                  for (let i = 0; i < d.length; i += 4)
                    if (
                      d[i + 3] > 100 &&
                      Math.max(d[i], d[i + 1], d[i + 2]) -
                        Math.min(d[i], d[i + 1], d[i + 2]) >
                        40
                    )
                      count++;
                  return count;
                }, 0),
              ),
            { timeout: 20000 },
          )
          .toBeGreaterThan(1000);
        await withinLeftPane();
        // A duplicated crop can still have plenty of colored pixels. Require
        // all three fixture colors, not merely a non-empty image layer.
        await expect
          .poll(
            () =>
              layer.locator(selector).evaluateAll((nodes) => {
                const counts = [0, 0, 0];
                for (const canvas of nodes) {
                  if (!canvas.width || !canvas.height) continue;
                  const d = canvas
                    .getContext("2d")
                    .getImageData(0, 0, canvas.width, canvas.height).data;
                  for (let i = 0; i < d.length; i += 4)
                    if (d[i + 3] > 100)
                      for (let c = 0; c < 3; c++)
                        if (
                          d[i + c] > d[i + ((c + 1) % 3)] * 1.2 &&
                          d[i + c] > d[i + ((c + 2) % 3)] * 1.2
                        )
                          counts[c]++;
                }
                return Math.min(...counts);
              }),
            { timeout: 15000 },
          )
          .toBeGreaterThan(100);
        const report = await readFile(
          resolve(output, `yazi-${protocol}-env.txt`),
          "utf8",
        );
        expect(report).toMatch(
          kittyOnly ? /Drivers\.matches: KgpOld/ : /Drivers\.matches: Sixel/,
        );
        expect(report).toMatch(/Zellij version\s+: 0\.45\.1/);
        await page.screenshot({
          path: resolve(output, `04-yazi-${protocol}.png`),
        });
        checks.push(
          `Yazi 26.9.1: real ${protocol} preview inside a Zellij split pane`,
        );
        const original = await bounds();
        action("resize", "decrease", "right");
        await expect
          .poll(async () => (await bounds()).maxX, { timeout: 15000 })
          .toBeLessThan(original.maxX);
        await expect.poll(ink, { timeout: 15000 }).toBeGreaterThan(1000);
        await withinLeftPane();
        action("toggle-fullscreen");
        await expect
          .poll(async () => (await bounds()).maxX, { timeout: 15000 })
          .toBeGreaterThan(original.maxX);
        action("toggle-fullscreen");
        await expect
          .poll(async () => (await bounds()).maxX, { timeout: 15000 })
          .toBeLessThan(original.maxX);
        await page
          .getByRole("button", { name: "放大字体", exact: true })
          .click();
        await page
          .getByRole("button", { name: "放大字体", exact: true })
          .click();
        await expect.poll(ink, { timeout: 15000 }).toBeGreaterThan(1000);
        await page
          .getByRole("button", { name: "缩小字体", exact: true })
          .click();
        await page
          .getByRole("button", { name: "缩小字体", exact: true })
          .click();
        await withinLeftPane();
        checks.push(
          `Yazi ${protocol}: pane resize, fullscreen and font zoom restore without spill`,
        );
        await page.screenshot({
          path: resolve(output, `05-yazi-${protocol}-zoom.png`),
        });
        action("write-chars", "G");
        await expect
          .poll(() => action("dump-screen"), { timeout: 15000 })
          .toContain("45-scroll.png");
        await expect.poll(ink, { timeout: 15000 }).toBeGreaterThan(1000);
        action("write-chars", "gg");
        await expect
          .poll(() => action("dump-screen"), { timeout: 15000 })
          .toContain("01-image.png");
        await expect.poll(ink, { timeout: 15000 }).toBeGreaterThan(1000);
        checks.push(
          `Yazi ${protocol}: scroll 45-file directory to bottom and back with live image preview`,
        );
        await page.screenshot({
          path: resolve(output, `06-yazi-${protocol}-scroll.png`),
        });
        action("write-chars", "j");
        await expect.poll(ink, { timeout: 15000 }).toBe(0);
        action("write-chars", "k");
        await expect.poll(ink, { timeout: 15000 }).toBeGreaterThan(1000);
        action("write-chars", "q");
        await expect.poll(ink, { timeout: 15000 }).toBe(0);
        checks.push(
          `Yazi ${protocol}: image/text/image navigation and quit clear correctly in Zellij`,
        );
        await page.screenshot({
          path: resolve(output, `07-yazi-${protocol}-cleanup.png`),
        });
      } catch (error) {
        failures.push({ protocol: `yazi-${protocol}`, message: error.message });
        await page.screenshot({
          path: resolve(output, `yazi-${protocol}-failure.png`),
        });
      } finally {
        await writeFile(
          resolve(output, `yazi-${protocol}-protocol-trace.json`),
          JSON.stringify(await page.evaluate(() => window.lumenTrace), null, 2),
        );
        await copyFile(
          resolve(run, "temp/zellij/zellij-log/zellij-0.log"),
          resolve(output, `yazi-${protocol}-inner-pty.log`),
        );
        execFileSync(zellij, ["kill-session", session], {
          env,
          windowsHide: true,
          timeout: 12000,
        });
        session = undefined;
        await expect
          .poll(() => readFile(done, "utf8").catch(() => ""), {
            timeout: 15000,
          })
          .toBe("done");
        await expect.poll(ink, { timeout: 15000 }).toBe(0);
      }
    }
  if (logs.includes("PAGE ERROR")) throw new Error(logs);
  await writeFile(
    resolve(output, "result.json"),
    JSON.stringify(
      { version, runtimeResolution, passed: checks, failures, logs },
      null,
      2,
    ),
  );
  console.log(JSON.stringify({ version, passed: checks, failures }, null, 2));
  if (failures.length) process.exitCode = 1;
} catch (error) {
  if (page)
    await writeFile(
      resolve(output, "protocol-trace.json"),
      JSON.stringify(
        (await page.evaluate(() => window.lumenTrace).catch(() => [])) ?? [],
        null,
        2,
      ),
    );
  await page
    ?.screenshot({ path: resolve(output, "failure.png") })
    .catch(() => {});
  await writeFile(
    resolve(output, "failure.log"),
    `${error.stack}\n${logs}\n${checks.join("\n")}`,
  );
  throw error;
} finally {
  if (session)
    try {
      execFileSync(zellij, ["kill-session", session], {
        env,
        windowsHide: true,
        timeout: 5000,
      });
    } catch {}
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
