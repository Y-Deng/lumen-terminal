import { test, expect } from "@playwright/test";
// Context emulation alone leaves ResizeObserver.devicePixelContentBoxSize
// at the host's scale. Force the browser scale too, as on a real 2x display.
test.use({
  deviceScaleFactor: 2,
  launchOptions: { args: ["--force-device-scale-factor=2"] },
});
test("negative images survive renderer fallback and recreation at 2x DPI", async ({
  page,
}) => {
  await page.goto("/tests/graphics-harness.html?webgl");
  await page.waitForFunction(() => !!window.graphicsHarness);
  const write = (s: string) =>
    page.evaluate((s) => window.graphicsHarness.write(s), s);
  const pixel = () =>
    page.evaluate(() => window.graphicsHarness.screenPixel(1.1, 0.1));
  await write(
    "\x1b[?25l\x1b_Ga=T,i=1,f=24,s=1,v=1,c=4,r=3,z=-1,C=1;/wAA\x1b\\",
  );
  expect(await pixel()).toEqual([255, 0, 0, 255]);
  await page.evaluate(() => window.graphicsHarness.renderer(false));
  await write("");
  await expect(page.locator(".lumen-kitty-underlay")).toHaveCSS(
    "display",
    "block",
  );
  await page.evaluate(() => window.graphicsHarness.renderer(true));
  await write("");
  expect(await pixel()).toEqual([255, 0, 0, 255]);
  await write("\x1bc");
  await expect.poll(pixel).toEqual([20, 24, 27, 255]);
});
