import { sampleWebm } from "./fixtures/webm";
import { test, expect } from "@playwright/test";
test.beforeEach(async ({ page }) => {
  await page.addInitScript(() =>
    localStorage.setItem("lumen.compact-ui.v1", "false"),
  );
});

test("welcome renders math, communicates native boundary and has no runtime errors", async ({
  page,
}) => {
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  await page.goto("/");
  await expect(
    page.getByRole("heading", { name: "思路，不止于字符。" }),
  ).toBeVisible();
  await expect(page.getByText("浏览器预览 · 终端需要桌面客户端")).toBeVisible();
  await expect(page.locator(".katex-display")).toHaveCount(1);
  await expect(page.locator(".katex-error")).toHaveCount(0);
  await page.screenshot({ path: "test-results/workspace.png" });
  expect(errors).toEqual([]);
});
test("formula source can be edited and rendered", async ({ page }) => {
  await page.goto("/");
  await page.getByRole("button", { name: "公式示例" }).click();
  await expect(page.locator(".katex-display")).toHaveCount(1);
  await expect(page.locator(".katex-error")).toHaveCount(0);
  await page.getByRole("button", { name: "源码", exact: true }).click();
  await page.getByRole("textbox", { name: "预览源码" }).fill("E = mc^2");
  await page.getByRole("button", { name: "预览", exact: true }).click();
  await expect(page.locator(".katex")).toContainText("E");
  await page.getByRole("button", { name: "展开预览" }).click();
  await expect(page.getByRole("region", { name: "终端工作区" })).toBeHidden();
  await page.getByRole("button", { name: "恢复分屏" }).click();
  await expect(page.getByRole("region", { name: "终端工作区" })).toBeVisible();
});
test("untrusted markdown cannot execute HTML or fetch remote images", async ({
  page,
}) => {
  const remote: string[] = [];
  page.on("request", (request) => {
    if (request.url().includes("attacker.invalid")) remote.push(request.url());
  });
  await page.goto("/");
  await page.getByLabel("选择本地预览文件").setInputFiles({
    name: "untrusted.md",
    mimeType: "text/plain",
    buffer: Buffer.from(
      '# Safe document\n\n<script>document.title="PWNED"</script>\n\n<img src=x onerror="document.title=\'PWNED\'">\n\n![tracking](https://attacker.invalid/image.png)\n\n[unsafe](javascript:alert(1))\n\n$$\\href{javascript:alert(1)}{click}$$',
    ),
  });
  await expect(
    page.getByRole("heading", { name: "Safe document" }),
  ).toBeVisible();
  await expect(page.locator(".blocked-image")).toBeVisible();
  expect(await page.title()).toBe("Lumen — A little more than a terminal");
  expect(remote).toEqual([]);
  await expect(
    page.locator(".markdown-body script, .markdown-body img, .markdown-body a"),
  ).toHaveCount(0);
});
test("loads UTF-8 document and SVG as isolated image", async ({ page }) => {
  await page.goto("/");
  await page.getByLabel("选择本地预览文件").setInputFiles({
    name: "中文.md",
    mimeType: "text/plain",
    buffer: Buffer.from("# 本地文档\n\n公式 $x^2$"),
  });
  await expect(page.getByRole("heading", { name: "本地文档" })).toBeVisible();
  await page.getByLabel("选择本地预览文件").setInputFiles({
    name: "plot.svg",
    mimeType: "image/svg+xml",
    buffer: Buffer.from(
      '<svg xmlns="http://www.w3.org/2000/svg" width="200" height="100"><rect width="200" height="100" fill="#b4ddba"/><script>parent.document.title="PWNED"</script></svg>',
    ),
  });
  const img = page.getByRole("img", { name: "plot.svg" });
  await expect(img).toBeVisible();
  await expect
    .poll(() => img.evaluate((el: HTMLImageElement) => el.naturalWidth))
    .toBe(200);
  expect(await page.title()).toBe("Lumen — A little more than a terminal");
});
test("keyboard controls, splitter and guide remain usable", async ({
  page,
}) => {
  await page.goto("/");
  const splitter = page.getByRole("separator");
  await splitter.focus();
  await page.keyboard.press("ArrowRight");
  await expect(splitter).toHaveAttribute("aria-valuenow", "50");
  await page.keyboard.press("Control+Shift+b");
  await expect(page.getByRole("region", { name: "富媒体预览" })).toBeHidden();
  await page.keyboard.press("Control+Shift+b");
  await expect(page.getByRole("region", { name: "富媒体预览" })).toBeVisible();
  await page.keyboard.press("Control+Shift+p");
  await expect(page.getByRole("dialog", { name: "快捷操作" })).toBeVisible();
  await page
    .getByRole("dialog")
    .getByRole("button", { name: "使用指南" })
    .click();
  await expect(page.getByRole("dialog", { name: "使用指南" })).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await page.setViewportSize({ width: 1000, height: 700 });
  await page.screenshot({ path: "test-results/compact.png" });
  expect(
    await page.evaluate(
      () => document.documentElement.scrollWidth <= innerWidth,
    ),
  ).toBe(true);
});
test("local WebM loads as playable media without autoplay", async ({
  page,
}) => {
  await page.goto("/");
  await page.getByLabel("选择本地预览文件").setInputFiles({
    name: "sample.webm",
    mimeType: "video/webm",
    buffer: Buffer.from(sampleWebm, "base64"),
  });
  const player = page.locator("video");
  await expect(player).toBeVisible();
  await expect
    .poll(() => player.evaluate((el: HTMLVideoElement) => el.readyState))
    .toBeGreaterThanOrEqual(1);
  expect(await player.evaluate((el: HTMLVideoElement) => el.paused)).toBe(true);
  await player.evaluate((el: HTMLVideoElement) => el.play());
  await expect
    .poll(() => player.evaluate((el: HTMLVideoElement) => el.currentTime))
    .toBeGreaterThan(0);
});
