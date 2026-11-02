import { expect, test, type Page } from "@playwright/test";
const chord = async (page: Page, prefix: string, key: string) => {
  await page.keyboard.press(`Control+${prefix}`);
  await page.keyboard.press(key);
};
test.beforeEach(async ({ page }) => {
  await page.goto("/");
});
test("default compact workspace fills the viewport and preference can be reversed", async ({
  page,
}) => {
  await expect(page.locator(".app-shell")).toHaveClass(/compact-ui/);
  for (const cls of [
    "sidebar",
    "topbar",
    "workspace-intro",
    "app-footer",
    "terminal-meta",
    "terminal-bottom",
  ])
    await expect(page.locator(`.${cls}`)).toBeHidden();
  await page.keyboard.press("Alt+n");
  const box = (await page.locator(".terminal-stack").boundingBox())!;
  expect(box.x).toBe(0);
  expect(box.width).toBe(1440);
  expect(box.height).toBeGreaterThan(900);
  await expect(page.locator(".tiled-window .floating-titlebar")).toBeHidden();
  const node = await page.locator(".terminal-layer").elementHandle();
  await page.keyboard.press("Control+Shift+h");
  await expect(page.locator(".sidebar")).toBeVisible();
  expect(await node!.evaluate((el) => el.isConnected)).toBe(true);
  await page.reload();
  await expect(page.locator(".app-shell")).toHaveClass(/full-ui/);
});
test("Zellij pane focus, split, resize, move and maximize are keyboard-only", async ({
  page,
}) => {
  await page.keyboard.press("Alt+n");
  const first = await page
    .locator(".terminal-layer")
    .getAttribute("data-pane-id");
  await chord(page, "p", "r");
  await chord(page, "p", "d");
  await expect(page.locator(".tiled-window:visible")).toHaveCount(3);
  const focused = page.locator(".terminal-layer.focused");
  const id = await focused.getAttribute("data-pane-id"),
    before = (await focused.boundingBox())!;
  await chord(page, "n", "k");
  expect((await focused.boundingBox())!.height).toBeGreaterThan(before.height);
  await page.keyboard.press("Escape");
  await chord(page, "h", "h");
  expect((await focused.boundingBox())!.x).toBe(0);
  await page.keyboard.press("Escape");
  await chord(page, "p", "f");
  await expect(page.locator(".tiled-window:visible")).toHaveCount(1);
  await chord(page, "p", "f");
  await expect(page.locator(".tiled-window:visible")).toHaveCount(3);
  await chord(page, "p", "l");
  expect(await focused.getAttribute("data-pane-id")).toBe(first);
  expect(await focused.getAttribute("data-pane-id")).not.toBe(id);
  await page.keyboard.press("Escape");
});
test("Alt F creates, hides and reveals a float; embed and frame keys preserve DOM", async ({
  page,
}) => {
  await page.keyboard.press("Alt+n");
  await page.keyboard.press("Alt+f");
  const float = page.locator(".floating-window"),
    node = await float.elementHandle();
  expect(
    (await float.locator(".floating-titlebar").boundingBox())!.height,
  ).toBeLessThanOrEqual(20);
  await page.keyboard.press("Alt+f");
  await expect(float).toBeHidden();
  await page.keyboard.press("Alt+f");
  await expect(float).toBeVisible();
  await chord(page, "p", "e");
  await expect(page.locator(".tiled-window:visible")).toHaveCount(2);
  expect(await node!.evaluate((el) => el.isConnected)).toBe(true);
  await chord(page, "p", "z");
  await expect(
    page.locator(".tiled-window .floating-titlebar").first(),
  ).toBeVisible();
  await chord(page, "p", "z");
  await expect(
    page.locator(".tiled-window .floating-titlebar").first(),
  ).toBeHidden();
});
test("tab create, rename, last/select, reorder and close confirmation work without mouse", async ({
  page,
}) => {
  await page.keyboard.press("Alt+n");
  await chord(page, "t", "n");
  await expect(page.getByRole("tab")).toHaveCount(2);
  await expect(page.locator(".terminal-layer:visible")).toHaveCount(1);
  await chord(page, "t", "r");
  const name = page.getByRole("textbox", { name: "工作区名称" });
  await expect(name).toBeFocused();
  await name.fill("我的编辑器");
  await name.press("Enter");
  await expect(page.getByRole("tab", { name: "我的编辑器" })).toHaveAttribute(
    "aria-selected",
    "true",
  );
  await chord(page, "t", "r");
  await name.fill("不应提交");
  await name.press("Escape");
  await expect(page.getByRole("tab", { name: "我的编辑器" })).toHaveAttribute(
    "aria-selected",
    "true",
  );
  await chord(page, "t", "1");
  await chord(page, "t", "Tab");
  await expect(page.getByRole("tab", { name: "我的编辑器" })).toHaveAttribute(
    "aria-selected",
    "true",
  );
  await page.keyboard.press("Escape");
  await page.keyboard.press("Alt+i");
  await expect(page.getByRole("tab").first()).toHaveText("我的编辑器");
  await chord(page, "t", "x");
  await page.keyboard.press("Escape");
  await expect(page.getByRole("tab")).toHaveCount(2);
  await chord(page, "t", "x");
  await page.keyboard.press("Enter");
  await expect(page.getByRole("tab")).toHaveCount(1);
});
test("lock bypasses all app shortcuts; modal keys never execute layout commands", async ({
  page,
}) => {
  await page.keyboard.press("Alt+n");
  await page.keyboard.press("Control+g");
  for (const key of [
    "Control+p",
    "Control+Shift+t",
    "Control+Shift+h",
    "Alt+f",
    "Control+o",
  ])
    await page.keyboard.press(key);
  await expect(page.locator(".app-shell")).toHaveAttribute(
    "data-key-mode",
    "locked",
  );
  await expect(page.locator(".terminal-layer")).toHaveCount(1);
  await expect(page.locator(".app-shell")).toHaveClass(/compact-ui/);
  await page.keyboard.press("Control+g");
  await page.keyboard.press("Control+Shift+p");
  await expect(page.getByRole("dialog")).toBeVisible();
  await page.keyboard.press("Alt+n");
  await page.keyboard.press("Control+p");
  await page.keyboard.press("r");
  await expect(page.locator(".terminal-layer")).toHaveCount(1);
  await page.keyboard.press("Escape");
  await chord(page, "p", "x");
  await expect(page.getByRole("dialog")).toBeVisible();
  await page.keyboard.press("Enter");
  await expect(page.locator(".terminal-layer")).toHaveCount(0);
  await page.getByRole("button", { name: "新建终端", exact: true }).click();
  await expect(page.locator(".terminal-layer")).toHaveCount(1);
});
test("compact workspace remains usable at small viewport; layout save restores it", async ({
  page,
}) => {
  await page.setViewportSize({ width: 800, height: 500 });
  await page.keyboard.press("Alt+n");
  await chord(page, "p", "r");
  await page.keyboard.press("Control+Shift+s");
  await page.reload();
  await expect(page.locator(".tiled-window")).toHaveCount(2);
  const box = (await page.locator(".terminal-stack").boundingBox())!;
  expect(box.width).toBe(800);
  expect(box.height).toBeGreaterThan(440);
  await page.screenshot({ path: "test-results/compact-small.png" });
});
