import { test, expect, type Page } from "@playwright/test";
import { deflateSync } from "node:zlib";
const kgp = (h: string, p?: string) =>
  `\x1b_G${h}${p === undefined ? "" : ";" + p}\x1b\\`;
const data = (...b: number[]) => Buffer.from(b).toString("base64");
const tallRed = data(...Array.from({ length: 8 }, () => [255, 0, 0]).flat());
const write = (p: Page, s: string) =>
  p.evaluate((s) => window.graphicsHarness.write(s), s);
const pixel = (p: Page, x: number, y: number) =>
  p.evaluate(([x, y]) => window.graphicsHarness.pixel(x, y), [x, y]);
const screen = (p: Page, x: number, y: number) =>
  p.evaluate(([x, y]) => window.graphicsHarness.screenPixel(x, y), [x, y]);
const reply = (p: Page) => p.evaluate(() => window.graphicsHarness.replies());
test.beforeEach(async ({ page }) => {
  await page.goto("/tests/graphics-harness.html?webgl");
  await page.waitForFunction(() => !!window.graphicsHarness);
});

test("negative z is above backgrounds but below real glyphs, deeper z is below nondefault backgrounds", async ({
  page,
}) => {
  const errors: string[] = [];
  page.on("pageerror", (e) => errors.push(e.message));
  await write(
    page,
    "\x1b[?25l\x1b[38;2;255;255;255m\x1b[48;2;0;0;255m█   \x1b[0m\x1b[H" +
      kgp("a=T,i=1,f=24,s=1,v=1,c=4,r=3,z=-1,C=1", data(255, 0, 0)),
  );
  expect(await screen(page, 1.1, 0.1)).toEqual([255, 0, 0, 255]);
  expect(await screen(page, 0.5, 0.5)).toEqual([255, 255, 255, 255]);
  await write(
    page,
    kgp("a=p,i=1,p=1,c=4,r=3,z=-1073741825,C=1") + kgp("a=d,d=i,i=1"),
  );
  await write(page, kgp("a=p,i=1,p=1,c=4,r=3,z=-1073741825,C=1"));
  expect(await screen(page, 1.1, 0.1)).toEqual([0, 0, 255, 255]);
  expect(await screen(page, 1.1, 1.1)).toEqual([255, 0, 0, 255]);
  await write(page, kgp("a=p,i=1,p=1,c=4,r=3,z=-1073741824,C=1"));
  expect(await screen(page, 1.1, 0.1)).toEqual([255, 0, 0, 255]);
  expect(errors).toEqual([]);
});
test("negative layers alpha blend, keep glyph atlas intact after redraw and clear cleanly", async ({
  page,
}) => {
  await write(
    page,
    "\x1b[?25l" +
      kgp("a=T,i=1,f=24,s=1,v=1,c=4,r=3,z=-2,C=1", data(255, 0, 0)) +
      kgp("a=T,i=2,f=32,s=1,v=1,c=4,r=3,z=-1,C=1", data(0, 0, 255, 128)),
  );
  const color = await screen(page, 1.1, 0.1);
  expect(color[0]).toBeCloseTo(127, 0);
  expect(color[2]).toBeCloseTo(128, 0);
  await write(page, "\x1b[38;2;255;255;255m█\x1b[2;1H█");
  expect(await screen(page, 0.5, 0.5)).toEqual([255, 255, 255, 255]);
  expect(await screen(page, 0.5, 1.5)).toEqual([255, 255, 255, 255]);
  await write(page, "\x1b[2J");
  expect(await screen(page, 1.1, 0.1)).toEqual([20, 24, 27, 255]);
});

test("DOM fallback really shows text above negative images", async ({
  page,
}) => {
  await page.goto("/tests/graphics-harness.html");
  await page.waitForFunction(() => !!window.graphicsHarness);
  await write(
    page,
    "\x1b[?25l\x1b[38;2;255;255;255m\x1b[48;2;0;0;255m█  \x1b[H" +
      kgp("a=T,i=1,f=24,s=1,v=1,c=4,r=3,z=-1,C=1", data(255, 0, 0)),
  );
  const shot = await page.locator(".xterm-screen").screenshot();
  const colors = await page.evaluate(async (b64) => {
    const bitmap = await createImageBitmap(
      new Blob([Uint8Array.from(atob(b64), (c) => c.charCodeAt(0))], {
        type: "image/png",
      }),
    );
    const c = document.createElement("canvas");
    c.width = bitmap.width;
    c.height = bitmap.height;
    const ctx = c.getContext("2d")!;
    ctx.drawImage(bitmap, 0, 0);
    return [0.5, 1.5].map((x) => [
      ...ctx.getImageData(
        Math.floor((x * c.width) / 80),
        Math.floor((0.5 * c.height) / 24),
        1,
        1,
      ).data,
    ]);
  }, shot.toString("base64"));
  expect(colors).toEqual([
    [255, 255, 255, 255],
    [255, 0, 0, 255],
  ]);
});
test("indexed opaque and alpha pixels follow SGR palette, theme changes and OSC updates", async ({
  page,
}) => {
  await page.evaluate(() =>
    window.graphicsHarness.theme({
      red: "#ff0000",
      background: "#112233",
      foreground: "#aabbcc",
    }),
  );
  await write(
    page,
    kgp("a=T,i=1,f=8,s=4,v=1,c=4,r=1,C=1", data(1, 248, 249, 255)),
  );
  expect(await pixel(page, 0.1, 0.1)).toEqual([255, 0, 0, 255]);
  expect(await pixel(page, 1.1, 0.1)).toEqual([17, 34, 51, 255]);
  expect(await pixel(page, 2.1, 0.1)).toEqual([170, 187, 204, 255]);
  await write(page, "\x1b]4;1;rgb:00/ff/00\x1b\\");
  expect(await pixel(page, 0.1, 0.1)).toEqual([0, 255, 0, 255]);
  await page.evaluate(() =>
    window.graphicsHarness.theme({
      background: "#445566",
      foreground: "#010203",
    }),
  );
  await write(page, "");
  expect(await pixel(page, 1.1, 0.1)).toEqual([68, 85, 102, 255]);
  expect(await pixel(page, 3.1, 0.1)).toEqual([1, 2, 3, 255]);
  await write(
    page,
    kgp("a=d,d=A") +
      kgp("a=T,i=2,f=16,s=2,v=1,c=2,r=1,C=1", data(249, 128, 248, 0)),
  );
  expect((await pixel(page, 0.1, 0.1))[3]).toBe(128);
  expect((await pixel(page, 1.1, 0.1))[3]).toBe(0);
});
test("indexed special slots, compressed query, invalid lengths and animation rejection", async ({
  page,
}) => {
  await page.evaluate(() =>
    window.graphicsHarness.theme({
      foreground: "#010203",
      background: "#040506",
      selectionBackground: "#102030",
      selectionForeground: "#203040",
      cursor: "#304050",
      cursorAccent: "#405060",
    }),
  );
  await write(
    page,
    kgp("a=T,i=1,f=8,s=6,v=1,c=6,r=1,C=1", data(250, 251, 252, 253, 254, 255)),
  );
  expect(await pixel(page, 1.1, 0.1)).toEqual([32, 48, 64, 255]);
  expect(await pixel(page, 2.1, 0.1)).toEqual([48, 64, 80, 255]);
  expect(await pixel(page, 3.1, 0.1)).toEqual([64, 80, 96, 255]);
  expect(await pixel(page, 4.1, 0.1)).toEqual([1, 2, 3, 255]);
  await reply(page);
  await write(
    page,
    kgp(
      "a=q,i=2,f=8,s=1,v=1,o=z",
      deflateSync(Buffer.from([1])).toString("base64"),
    ),
  );
  expect((await reply(page))[0]).toContain("OK");
  for (const h of ["a=a,i=1,s=3", "a=c,i=1,r=1,c=1", "a=f,i=1,f=24,s=1,v=1"]) {
    await write(page, kgp(h, h.startsWith("a=f") ? data(1, 2, 3) : undefined));
    expect((await reply(page))[0]).toContain("ENOTSUP");
  }
  await write(page, kgp("a=q,i=2,f=16,s=1,v=1", data(1)));
  expect((await reply(page))[0]).toContain("EINVAL");
});
test("loading animation waits, resumes, skips gapless frames and stops a finite loop", async ({
  page,
}) => {
  await page.clock.install();
  await write(
    page,
    kgp("a=T,i=1,f=24,s=1,v=1,c=3,r=2,C=1", data(255, 0, 0)) +
      kgp("a=a,i=1,s=2"),
  );
  await write(
    page,
    kgp("a=f,i=1,f=24,s=1,v=1,z=-1", data(0, 0, 255)) +
      kgp("a=f,i=1,f=24,s=1,v=1,z=100", data(0, 255, 0)),
  );
  expect(await pixel(page, 0.1, 0.1)).toEqual([0, 255, 0, 255]);
  await page.clock.runFor(150);
  await write(page, kgp("a=f,i=1,f=24,s=1,v=1,z=100", data(255, 255, 0)));
  expect(await pixel(page, 0.1, 0.1)).toEqual([255, 255, 0, 255]);
  await write(page, kgp("a=a,i=1,s=1,c=1") + kgp("a=a,i=1,s=3,v=2"));
  await page.clock.runFor(240);
  await write(page, "");
  expect(await pixel(page, 0.1, 0.1)).toEqual([255, 255, 0, 255]);
  await page.clock.runFor(500);
  expect(await pixel(page, 0.1, 0.1)).toEqual([255, 255, 0, 255]);
});
test("frame deltas snapshot their base, replace transparent pixels, delete current and renumber", async ({
  page,
}) => {
  await write(
    page,
    kgp("a=T,i=1,f=24,s=2,v=1,c=4,r=2,C=1", data(255, 0, 0, 255, 0, 0)) +
      kgp("a=f,i=1,f=24,s=1,v=1,x=1,c=1", data(0, 255, 0)) +
      kgp("a=f,i=1,r=1,f=24,s=2,v=1", data(0, 0, 255, 0, 0, 255)) +
      kgp("a=a,i=1,c=2"),
  );
  expect(await pixel(page, 0.1, 0.1)).toEqual([255, 0, 0, 255]);
  expect(await pixel(page, 3.1, 0.1)).toEqual([0, 255, 0, 255]);
  await write(page, kgp("a=f,i=1,r=2,f=32,s=1,v=1,X=1", data(0, 0, 0, 0)));
  expect((await pixel(page, 0.1, 0.1))[3]).toBe(0);
  await write(page, kgp("a=d,d=f,i=1,r=1"));
  expect((await pixel(page, 0.1, 0.1))[3]).toBe(0);
  await write(page, kgp("a=d,d=f,i=1,r=99"));
  expect((await pixel(page, 3.1, 0.1))[1]).toBe(255);
  await write(page, kgp("a=d,d=F,i=1,r=1"));
  await expect(page.locator(".lumen-kitty-layer")).toBeHidden();
});
test("frame edits and composition reject invalid rectangles without damaging stored data", async ({
  page,
}) => {
  await write(page, kgp("a=T,i=1,f=24,s=1,v=1,c=2,r=2,C=1", data(255, 0, 0)));
  await reply(page);
  for (const h of [
    "a=f,i=1,r=2,f=24,s=1,v=1",
    "a=f,i=1,x=1,f=24,s=1,v=1",
    "a=c,i=1,r=1,c=1",
    "a=a,i=1,s=9",
  ]) {
    await write(
      page,
      kgp(h, h.startsWith("a=f") ? data(0, 255, 0) : undefined),
    );
    expect((await reply(page))[0]).toMatch(/ENOENT|EINVAL/);
    expect(await pixel(page, 0.1, 0.1)).toEqual([255, 0, 0, 255]);
  }
});
test("partial scroll regions move enclosed images, freeze crossing images and clip permanently", async ({
  page,
}) => {
  await write(
    page,
    "\x1b[5;1H" +
      kgp("a=T,i=1,f=24,s=2,v=4,c=2,r=2,C=1", tallRed) +
      "\x1b[3;6H" +
      kgp("a=T,i=2,f=24,s=1,v=1,c=2,r=3,C=1", data(0, 255, 0)) +
      "\x1b[4;10r\x1b[10;1H\n",
  );
  expect(await pixel(page, 0.1, 3.1)).toEqual([255, 0, 0, 255]);
  expect(await pixel(page, 0.1, 4.7)).toEqual([255, 0, 0, 255]);
  expect(await pixel(page, 5.1, 2.1)).toEqual([0, 255, 0, 255]);
  await write(page, "\n");
  expect((await pixel(page, 0.1, 2.1))[3]).toBe(0);
  await write(page, "\x1b[2T");
  expect((await pixel(page, 0.1, 4.1))[3]).toBe(0); // clipped portion cannot reappear
  expect(await pixel(page, 0.1, 5.5)).toEqual([255, 0, 0, 255]);
  expect(await pixel(page, 5.1, 2.1)).toEqual([0, 255, 0, 255]);
});

test("top-zero partial margins preserve images outside the region and never resurrect bottom clipping", async ({
  page,
}) => {
  await write(
    page,
    "\x1b[3;1H" +
      kgp("a=T,i=1,f=24,s=2,v=4,c=2,r=2,C=1", tallRed) +
      "\x1b[15;6H" +
      kgp("a=T,i=2,f=24,s=1,v=1,c=2,r=2,C=1", data(0, 255, 0)) +
      "\x1b[1;6r\x1b[6;1H\n",
  );
  expect(await pixel(page, 0.1, 1.1)).toEqual([255, 0, 0, 255]);
  expect(await pixel(page, 5.1, 14.1)).toEqual([0, 255, 0, 255]);
  await write(page, "\x1b[4T");
  expect(await pixel(page, 0.1, 5.1)).toEqual([255, 0, 0, 255]);
  await write(page, "\x1b[2S");
  expect(await pixel(page, 0.1, 3.1)).toEqual([255, 0, 0, 255]);
  expect((await pixel(page, 0.1, 4.1))[3]).toBe(0);
});

test("full-screen alternate scrolling clips permanently while normal history remains recoverable", async ({
  page,
}) => {
  await write(
    page,
    "\x1b[5;1H" +
      kgp("a=T,i=1,f=24,s=2,v=4,c=2,r=2,C=1", tallRed) +
      "\x1b[24;1H" +
      "\r\n".repeat(6),
  );
  expect((await pixel(page, 0.1, 0.1))[3]).toBe(0);
  await page.evaluate(() => window.graphicsHarness.scroll(-6));
  await write(page, "");
  expect(await pixel(page, 0.1, 4.1)).toEqual([255, 0, 0, 255]);
  await page.evaluate(() => window.graphicsHarness.scroll(6));
  await write(
    page,
    "\x1b[?1049h\x1b[H" +
      kgp("a=T,i=2,f=24,s=2,v=4,c=2,r=2,C=1", tallRed) +
      "\x1b[24;1H\n\x1b[H\x1bM",
  );
  expect((await pixel(page, 0.1, 0.1))[3]).toBe(0);
  expect(await pixel(page, 0.1, 1.5)).toEqual([255, 0, 0, 255]);
  await write(page, "\x1b[?1049l");
  await page.evaluate(() => window.graphicsHarness.scroll(-6));
  await write(page, "");
  expect(await pixel(page, 0.1, 4.1)).toEqual([255, 0, 0, 255]);
});

test("frame composition blends or replaces and allows nonoverlapping self-copy", async ({
  page,
}) => {
  await write(
    page,
    kgp("a=T,i=1,f=24,s=2,v=1,c=4,r=2,C=1", data(255, 0, 0, 255, 0, 0)) +
      kgp("a=f,i=1,f=32,s=1,v=1", data(0, 0, 255, 128)) +
      kgp("a=c,i=1,r=2,c=1,w=1,h=1"),
  );
  const blend = await pixel(page, 0.1, 0.1);
  expect(blend[0]).toBeCloseTo(127, 0);
  expect(blend[2]).toBeCloseTo(128, 0);
  expect(blend[3]).toBe(255);
  await write(page, kgp("a=c,i=1,r=2,c=1,w=1,h=1,C=1"));
  expect(await pixel(page, 0.1, 0.1)).toEqual([0, 0, 255, 128]);
  await write(page, kgp("a=c,i=1,r=1,c=1,w=1,h=1,x=1,C=1"));
  expect(await pixel(page, 3.1, 0.1)).toEqual([0, 0, 255, 128]);
  await write(page, kgp("a=c,i=1,r=2,c=1,w=1,h=1,X=1,x=1,C=1"));
  expect((await pixel(page, 3.1, 0.1))[3]).toBe(0);
});

test("frame limit rejects only appended frames, edits and subsequent deletion remain usable", async ({
  page,
}) => {
  await write(
    page,
    kgp("a=T,i=1,f=24,s=1,v=1,c=2,r=2,C=1", data(255, 0, 0)) +
      Array.from({ length: 255 }, () =>
        kgp("a=f,i=1,f=24,s=1,v=1,q=2", data(0, 255, 0)),
      ).join(""),
  );
  await reply(page);
  await write(page, kgp("a=f,i=1,f=24,s=1,v=1", data(0, 0, 255)));
  expect((await reply(page))[0]).toContain("ENOSPC");
  await write(
    page,
    kgp("a=f,i=1,r=256,f=24,s=1,v=1", data(0, 0, 255)) + kgp("a=a,i=1,c=256"),
  );
  expect(await pixel(page, 0.1, 0.1)).toEqual([0, 0, 255, 255]);
  await write(page, kgp("a=d,d=f,i=1,r=256"));
  expect(await pixel(page, 0.1, 0.1)).toEqual([0, 255, 0, 255]);
  await write(
    page,
    kgp("a=f,i=1,f=24,s=1,v=1", data(255, 255, 0)) + kgp("a=a,i=1,c=256"),
  );
  expect(await pixel(page, 0.1, 0.1)).toEqual([255, 255, 0, 255]);
});
test("reverse index and insert/delete lines keep image anchors and remove fully clipped placements", async ({
  page,
}) => {
  await write(
    page,
    "\x1b[4;10r\x1b[5;1H" +
      kgp("a=T,i=1,f=24,s=1,v=1,c=3,r=3,C=1", data(255, 0, 0)) +
      "\x1b[4;1H\x1bM",
  );
  expect(await pixel(page, 0.1, 5.1)).toEqual([255, 0, 0, 255]);
  await write(page, "\x1b[4;1H\x1b[2M");
  expect(await pixel(page, 0.1, 3.1)).toEqual([255, 0, 0, 255]);
  await write(page, "\x1b[4;1H\x1b[1L");
  expect(await pixel(page, 0.1, 4.1)).toEqual([255, 0, 0, 255]);
  await write(page, "\x1b[10S");
  await expect(page.locator(".lumen-kitty-layer")).toBeHidden();
});
