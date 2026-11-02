import { expect, test } from "@playwright/test";
test.beforeEach(async ({ page }) => {
  await page.addInitScript(() =>
    localStorage.setItem("lumen.compact-ui.v1", "false"),
  );
  await page.goto("/");
  await page.getByRole("button", { name: "显示或隐藏预览" }).click();
});
test("nested splits resize individually and float/tile without replacing DOM", async ({
  page,
}) => {
  await page.keyboard.press("Control+Shift+t");
  await page.getByRole("button", { name: "左右分屏", exact: true }).click();
  await page.getByRole("button", { name: "上下分屏", exact: true }).click();
  const panes = page.locator(".tiled-window:visible");
  await expect(panes).toHaveCount(3);
  const left = (await panes.nth(0).boundingBox())!,
    top = (await panes.nth(1).boundingBox())!,
    bottom = (await panes.nth(2).boundingBox())!;
  expect(top.x).toBeGreaterThan(left.x + left.width);
  expect(top.x).toBeCloseTo(bottom.x);
  expect(bottom.y).toBeGreaterThan(top.y + top.height);
  const horizontal = page.getByRole("separator", { name: "调整上下分屏" });
  await horizontal.focus();
  await page.keyboard.press("ArrowDown");
  await expect(horizontal).toHaveAttribute("aria-valuenow", "53");
  const vertical = page.getByRole("separator", { name: "调整左右分屏" }),
    bar = (await vertical.boundingBox())!;
  await page.mouse.move(bar.x + 3, bar.y + 40);
  await page.mouse.down();
  await page.mouse.move(bar.x + 53, bar.y + 40, { steps: 5 });
  await page.mouse.up();
  expect((await panes.nth(0).boundingBox())!.width).toBeGreaterThan(
    left.width + 40,
  );
  const id = await panes.nth(2).getAttribute("data-pane-id");
  const content = await panes
    .nth(2)
    .locator(".terminal-window-content")
    .elementHandle();
  await panes
    .nth(2)
    .getByRole("button", { name: "浮动窗口", exact: true })
    .click();
  await expect(page.locator(".floating-window")).toHaveAttribute(
    "data-pane-id",
    id!,
  );
  await page
    .locator(".floating-window")
    .getByRole("button", { name: "停靠窗口", exact: true })
    .click();
  await expect(panes).toHaveCount(3);
  expect(await content!.evaluate((el) => el.isConnected)).toBe(true);
  await page.screenshot({ path: "test-results/nested-splits.png" });
});
test("tabs switch and move sessions without unmount; workspace close requires confirmation", async ({
  page,
}) => {
  await page.keyboard.press("Control+Shift+t");
  const pane = page.locator(".terminal-layer"),
    node = await pane.elementHandle();
  await page.getByRole("button", { name: "新建工作区", exact: true }).click();
  await expect(pane).toBeHidden();
  await page.getByRole("button", { name: "重命名工作区", exact: true }).click();
  await page.getByRole("textbox", { name: "工作区名称" }).fill("编辑器");
  await page.getByRole("textbox", { name: "工作区名称" }).press("Enter");
  await page.getByRole("tab", { name: "工作区 1", exact: true }).click();
  await expect(pane).toBeVisible();
  await page
    .getByRole("combobox", { name: "移动当前终端到工作区" })
    .selectOption({ label: "编辑器" });
  await expect(
    page.getByRole("tab", { name: "编辑器", exact: true }),
  ).toHaveAttribute("aria-selected", "true");
  expect(await node!.evaluate((el) => el.isConnected)).toBe(true);
  await page
    .getByRole("button", { name: "关闭工作区 编辑器", exact: true })
    .click();
  await expect(
    page.getByRole("dialog", { name: "关闭工作区确认" }),
  ).toBeVisible();
  await page.getByRole("button", { name: "取消", exact: true }).click();
  await expect(pane).toBeVisible();
  await page
    .getByRole("button", { name: "关闭工作区 编辑器", exact: true })
    .click();
  await page
    .getByRole("button", { name: "关闭工作区并结束会话", exact: true })
    .click();
  await expect(pane).toHaveCount(0);
  await expect(page.getByRole("tab")).toHaveCount(1);
});
test("layout save restores after reload, and live restore preserves extra sessions", async ({
  page,
}) => {
  await page.keyboard.press("Control+Shift+t");
  await page.keyboard.press("Control+Alt+s");
  await page.getByRole("button", { name: "新建工作区", exact: true }).click();
  await page.keyboard.press("Control+Alt+n");
  const id = await page
    .locator(".floating-window")
    .getAttribute("data-pane-id");
  await page.getByRole("button", { name: "保存布局", exact: true }).click();
  const saved = await page.evaluate(() =>
    localStorage.getItem("lumen.workspace-layout.v1"),
  );
  expect(saved).toBeTruthy();
  await page.reload();
  await expect(page.locator(".session-item")).toHaveCount(3);
  await expect(page.getByRole("tab")).toHaveCount(2);
  await expect(page.locator(".floating-window:visible")).toHaveAttribute(
    "data-pane-id",
    id!,
  );
  const retained = await page.locator(".floating-window").elementHandle();
  await page.keyboard.press("Control+Shift+t");
  await page.getByRole("button", { name: "恢复布局", exact: true }).click();
  await expect(page.locator(".session-item")).toHaveCount(4);
  await expect(page.locator(".floating-window:visible")).toHaveCount(2);
  expect(await retained!.evaluate((el) => el.isConnected)).toBe(true);
  expect(
    await page.evaluate(() =>
      localStorage.getItem("lumen.workspace-layout.v1"),
    ),
  ).toBe(saved);
  await page.getByRole("tab", { name: "工作区 1", exact: true }).click();
  await expect(
    page.getByRole("separator", { name: "调整上下分屏" }),
  ).toBeVisible();
  await page
    .getByRole("button", { name: "清除已保存布局", exact: true })
    .click();
  expect(
    await page.evaluate(() =>
      localStorage.getItem("lumen.workspace-layout.v1"),
    ),
  ).toBeNull();
  await expect(page.locator(".session-item")).toHaveCount(4);
});
test("malformed storage fails safely and save errors leave live layout untouched", async ({
  page,
}) => {
  await page.keyboard.press("Control+Alt+n");
  await page.evaluate(() =>
    localStorage.setItem("lumen.workspace-layout.v1", "{broken"),
  );
  await page.getByRole("button", { name: "恢复布局", exact: true }).click();
  await expect(page.getByRole("status")).toContainText("无效");
  await expect(page.locator(".floating-window")).toHaveCount(1);
  await page.evaluate(() => {
    Storage.prototype.setItem = () => {
      throw new DOMException("Storage disabled", "QuotaExceededError");
    };
  });
  await page.getByRole("button", { name: "保存布局", exact: true }).click();
  await expect(page.getByRole("status")).toContainText("无法保存");
  await expect(page.locator(".floating-window")).toHaveCount(1);
  await page.reload();
  await expect(page.getByRole("status")).toContainText("启动布局未恢复");
  await expect(page.getByRole("tab")).toHaveCount(1);
});
test("deep tree fits small viewports and zoom restores siblings", async ({
  page,
}) => {
  await page.keyboard.press("Control+Shift+t");
  for (let i = 0; i < 7; i++)
    await page.keyboard.press(i % 2 ? "Control+Alt+s" : "Control+Alt+v");
  await page.setViewportSize({ width: 950, height: 650 });
  const panes = page.locator(".tiled-window:visible");
  await expect(panes).toHaveCount(8);
  const bounds = (await page.locator(".terminal-stack").boundingBox())!;
  for (const pane of await panes.all()) {
    const box = (await pane.boundingBox())!;
    expect(box.x + box.width).toBeLessThanOrEqual(bounds.x + bounds.width + 1);
    expect(box.y + box.height).toBeLessThanOrEqual(
      bounds.y + bounds.height + 1,
    );
  }
  // Use the large first pane; tiny deeply nested panes remain selectable through the sidebar.
  await panes.first().getByRole("button", { name: "最大化窗口" }).click();
  await expect(panes).toHaveCount(1);
  await panes.getByRole("button", { name: "还原窗口" }).click();
  await expect(panes).toHaveCount(8);
});
