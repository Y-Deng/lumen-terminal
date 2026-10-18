import { expect, test } from "@playwright/test";

test.beforeEach(async ({ page }) => {
  await page.addInitScript(() =>
    localStorage.setItem("lumen.compact-ui.v1", "false"),
  );
  await page.goto("/");
  await page.getByRole("button", { name: "显示或隐藏预览" }).click();
});

test("floating terminals drag, resize, maximize and dock without remounting", async ({
  page,
}) => {
  await page.getByRole("button", { name: "新建浮动终端", exact: true }).click();
  const pane = page.locator(".floating-window");
  await expect(pane).toContainText("未运行 Shell");
  const id = await pane.getAttribute("data-pane-id");
  await pane.evaluate((el) => {
    (window as any).originalPane = el;
    (window as any).originalContent = el.querySelector(
      ".terminal-window-content",
    );
  });
  const before = (await pane.boundingBox())!;
  const title = (await pane.locator(".floating-title").boundingBox())!;
  await page.mouse.move(title.x + 10, title.y + 5);
  await page.mouse.down();
  await page.mouse.move(title.x + 35, title.y + 15, { steps: 5 });
  await page.mouse.up();
  expect((await pane.boundingBox())!.x).toBeCloseTo(before.x + 25);
  const corner = (await pane.locator('[data-edge="se"]').boundingBox())!;
  await page.mouse.move(corner.x + 5, corner.y + 5);
  await page.mouse.down();
  await page.mouse.move(corner.x - 65, corner.y - 45, { steps: 5 });
  await page.mouse.up();
  const resized = (await pane.boundingBox())!;
  expect(resized.width).toBeCloseTo(before.width - 70);
  await pane.getByRole("button", { name: "最大化窗口" }).click();
  const stack = (await page.locator(".terminal-stack").boundingBox())!;
  expect((await pane.boundingBox())!.width).toBeCloseTo(stack.width);
  await pane.getByRole("button", { name: "还原窗口" }).click();
  expect(await pane.boundingBox()).toEqual(resized);
  await pane.getByRole("button", { name: "停靠窗口", exact: true }).click();
  await expect(page.locator(".docked-window:visible")).toHaveAttribute(
    "data-pane-id",
    id!,
  );
  await page.keyboard.press("Control+Alt+f");
  expect(await pane.boundingBox()).toEqual(resized);
  expect(
    await pane.evaluate(
      (el) =>
        el === (window as any).originalPane &&
        el.querySelector(".terminal-window-content") ===
          (window as any).originalContent,
    ),
  ).toBe(true);
  await page.screenshot({ path: "test-results/floating.png" });
});

test("floating z order, group visibility and focus cycling", async ({
  page,
}) => {
  await page.keyboard.press("Control+Shift+t");
  await page.keyboard.press("Control+Alt+n");
  await page.keyboard.press("Control+Alt+n");
  const panes = page.locator(".terminal-layer");
  await expect(panes).toHaveCount(3);
  const ids = await panes.evaluateAll((nodes) =>
    nodes.map((n) => n.getAttribute("data-pane-id")),
  );
  for (const id of ids) {
    await page.keyboard.press("Control+Alt+ArrowRight");
    await expect(page.locator(".terminal-layer.focused")).toHaveAttribute(
      "data-pane-id",
      id!,
    );
  }
  await page.keyboard.press("Control+Alt+h");
  await expect(page.locator(".floating-window:visible")).toHaveCount(0);
  await expect(panes).toHaveCount(3);
  await expect(page.locator(".docked-window")).toHaveClass(/focused/);
  await page.keyboard.press("Control+Alt+h");
  await expect(page.locator(".floating-window:visible")).toHaveCount(2);
  await page.locator(".session-item").nth(1).locator("button").first().click();
  const floats = page.locator(".floating-window");
  expect(
    Number(await floats.nth(0).evaluate((el) => getComputedStyle(el).zIndex)),
  ).toBeGreaterThan(
    Number(await floats.nth(1).evaluate((el) => getComputedStyle(el).zIndex)),
  );
  await floats.nth(0).getByRole("button", { name: "关闭窗口" }).click();
  await expect(panes).toHaveCount(2);
  await expect(floats).toHaveClass(/focused/);
});

test("workspace resize and preview expansion keep all floating windows reachable", async ({
  page,
}) => {
  await page.keyboard.press("Control+Alt+n");
  await page.setViewportSize({ width: 950, height: 650 });
  await page.getByRole("button", { name: "显示或隐藏预览" }).click();
  const pane = page.locator(".floating-window");
  await expect(async () => {
    const bounds = (await page.locator(".terminal-stack").boundingBox())!,
      box = (await pane.boundingBox())!;
    expect(box.x).toBeGreaterThanOrEqual(bounds.x);
    expect(box.y).toBeGreaterThanOrEqual(bounds.y);
    expect(box.x + box.width).toBeLessThanOrEqual(bounds.x + bounds.width + 1);
    expect(box.y + box.height).toBeLessThanOrEqual(
      bounds.y + bounds.height + 1,
    );
  }).toPass();
  await page.getByRole("button", { name: "展开预览" }).click();
  await expect(pane).toBeHidden();
  await page.getByRole("button", { name: "恢复分屏" }).click();
  await expect(pane).toBeVisible();
  await expect(pane.getByRole("button", { name: "关闭窗口" })).toBeVisible();
});

test("session limit applies to floating and docked terminals together", async ({
  page,
}) => {
  for (let i = 0; i < 10; i++) await page.keyboard.press("Control+Alt+n");
  await expect(page.locator(".session-item")).toHaveCount(8);
  await expect(
    page.getByRole("button", { name: "新建浮动终端", exact: true }),
  ).toBeDisabled();
  await page
    .locator(".floating-window.focused")
    .getByRole("button", { name: "关闭窗口" })
    .click();
  await expect(page.locator(".session-item")).toHaveCount(7);
  await expect(
    page.getByRole("button", { name: "新建浮动终端", exact: true }),
  ).toBeEnabled();
});
