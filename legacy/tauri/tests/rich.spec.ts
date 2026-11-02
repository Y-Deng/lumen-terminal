import { test, expect } from "@playwright/test";

const item = {
  id: "block",
  kind: "math",
  row: 2,
  col: 4,
  width: 80,
  height: 5,
  source: String.raw`\frac{a}{b}`,
};
const frame = {
  v: 1,
  owner: "nvim",
  rows: 24,
  cols: 100,
  background: "#14181b",
  foreground: "#d6dedc",
  items: [item],
};
test.beforeEach(async ({ page }) => {
  await page.goto("/tests/rich-harness.html");
  await page.waitForFunction(() => !!window.richHarness);
});

test("rich cells align to grid; resizing and switching buffers hide stale overlays", async ({
  page,
}) => {
  await page.evaluate((f) => window.richHarness.frame(f), frame);
  await expect(page.locator(".terminal-rich-item .katex")).toBeVisible();
  const screen = await page.locator(".xterm-screen").boundingBox();
  const box = await page.locator(".terminal-rich-item").boundingBox();
  expect(box!.x - screen!.x).toBeCloseTo((screen!.width * 4) / 100, 0);
  expect(box!.y - screen!.y).toBeCloseTo((screen!.height * 2) / 24, 0);
  await page.evaluate(() => window.richHarness.resize());
  await expect(page.locator(".terminal-rich-item")).toBeHidden();
  await page.evaluate((f) => window.richHarness.frame(f), {
    ...frame,
    cols: 80,
    items: [{ ...item, width: 76 }],
  });
  await expect(page.locator(".terminal-rich-item")).toBeVisible();
  await page.evaluate(() => window.richHarness.write("\x1b[?1049h"));
  await expect(page.locator(".terminal-rich-item")).toHaveCount(0);
});

test("empty snapshots and session shutdown clear rendered content", async ({
  page,
}) => {
  await page.evaluate((f) => window.richHarness.frame(f), frame);
  await expect(page.locator(".katex")).toBeVisible();
  await page.evaluate((f) => window.richHarness.frame(f), {
    ...frame,
    items: [],
  });
  await expect(page.locator(".terminal-rich-item")).toHaveCount(0);
  await page.evaluate((f) => window.richHarness.frame(f), frame);
  await expect(page.locator(".katex")).toBeVisible();
  await page.evaluate(() => window.richHarness.clear());
  await expect(page.locator(".terminal-rich-item")).toHaveCount(0);
});

test("untrusted formulas and SVG cannot inject DOM or fetch remote content", async ({
  page,
}) => {
  const remote: string[] = [];
  page.on("request", (request) => {
    if (request.url().includes("attacker.invalid")) remote.push(request.url());
  });
  await page.evaluate((f) => window.richHarness.frame(f), {
    ...frame,
    items: [
      {
        ...item,
        source: String.raw`\href{javascript:alert(1)}{x}\includegraphics{https://attacker.invalid/x.png}`,
      },
    ],
  });
  await expect(page.locator(".terminal-rich-item")).toBeVisible();
  await expect(
    page.locator(
      ".terminal-rich-layer a, .terminal-rich-layer script, .terminal-rich-layer iframe",
    ),
  ).toHaveCount(0);
  const data = Buffer.from(
    '<svg xmlns="http://www.w3.org/2000/svg" width="80" height="80"><script>document.body.dataset.pwn="1"</script><image href="https://attacker.invalid/a.png" width="80" height="80"/><rect width="40" height="40" fill="green"/></svg>',
  ).toString("base64");
  await page.evaluate((f) => window.richHarness.frame(f), {
    ...frame,
    items: [
      {
        id: "svg",
        kind: "image",
        row: 2,
        col: 4,
        width: 30,
        height: 6,
        data,
        mime: "image/svg+xml",
      },
    ],
  });
  await expect(page.locator(".terminal-rich-layer img")).toBeVisible();
  await expect
    .poll(() =>
      page
        .locator(".terminal-rich-layer img")
        .evaluate((el: HTMLImageElement) => el.naturalWidth),
    )
    .toBe(80);
  expect(await page.locator("body").getAttribute("data-pwn")).toBeNull();
  expect(remote).toEqual([]);
});
