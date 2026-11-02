import { test, expect, type Page } from "@playwright/test";
import { deflateSync } from "node:zlib";
import { DIACRITICS } from "../src/kitty-protocol";
const kgp = (header: string, payload?: string) =>
  `\x1b_G${header}${payload === undefined ? "" : ";" + payload}\x1b\\`;
const red = "/wAA",
  green = "AP8A",
  blue = "AAD/";
const write = (page: Page, data: string | number[]) =>
  page.evaluate((data) => window.graphicsHarness.write(data), data);
const pixel = (page: Page, x: number, y: number) =>
  page.evaluate(([x, y]) => window.graphicsHarness.pixel(x, y), [x, y]);
const replies = (page: Page) =>
  page.evaluate(() => window.graphicsHarness.replies());
const placement = (page: Page) => page.locator(".lumen-kitty-layer");
test.beforeEach(async ({ page }) => {
  await page.goto("/tests/graphics-harness.html?webgl");
  await page.waitForFunction(() => !!window.graphicsHarness);
});

test("Kitty capability query precedes DA; SIXEL and pixel-size queries are advertised", async ({
  page,
}) => {
  await write(page, kgp("a=q,i=31,s=1,v=1,f=24", "AAAA") + "\x1b[c\x1b[16t");
  const response = await replies(page);
  expect(response[0]).toBe("\x1b_Gi=31;OK\x1b\\");
  expect(response[1]).toContain(";4;");
  expect(response[2]).toMatch(/\x1b\[6;\d+;\d+t/);
  await expect(placement(page)).toBeHidden();
});
test("raw RGB, cursor policy, multiple placements and precise soft/hard deletion", async ({
  page,
}) => {
  await write(page, kgp("a=T,i=1,p=4,f=24,s=1,v=1,c=4,r=2,C=1", red));
  expect(await pixel(page, 0.1, 0.1)).toEqual([255, 0, 0, 255]);
  expect(await page.evaluate(() => window.graphicsHarness.cursor())).toEqual({
    x: 0,
    y: 0,
  });
  await write(page, "\x1b[4;8H" + kgp("a=p,i=1,p=5,c=2,r=2,C=1"));
  await expect(placement(page)).toHaveAttribute("data-placements", "2");
  await write(page, kgp("a=d,d=i,i=1,p=4"));
  expect(await pixel(page, 0.1, 0.1)).toEqual([0, 0, 0, 0]);
  expect(await pixel(page, 7.1, 3.1)).toEqual([255, 0, 0, 255]);
  await write(page, kgp("a=d,d=i,i=1") + kgp("a=p,i=1,c=2,r=2,C=1"));
  await expect(placement(page)).toHaveAttribute("data-placements", "1");
  await write(page, kgp("a=d,d=I,i=1") + kgp("a=p,i=1"));
  expect((await replies(page)).at(-1)).toContain("ENOENT");
});
test("cursor moves by placement dimensions and replacement does not leave ghosts", async ({
  page,
}) => {
  await write(page, kgp("a=T,i=1,p=1,f=24,s=1,v=1,c=4,r=3", red));
  expect(await page.evaluate(() => window.graphicsHarness.cursor())).toEqual({
    x: 4,
    y: 3,
  });
  await write(page, kgp("a=p,i=1,p=1,c=1,r=1,C=1"));
  await expect(placement(page)).toHaveAttribute("data-placements", "1");
  expect(await pixel(page, 0.1, 0.1)).toEqual([0, 0, 0, 0]);
});
test("byte-fragmented APC and chunked RGBA uploads are ordered and decoded only when complete", async ({
  page,
}) => {
  const first = kgp("a=T,i=2,p=1,f=32,s=2,v=1,c=4,r=1,C=1,m=1", "/wAA/wAA");
  for (let i = 0; i < first.length; i += 3)
    await write(page, [...Buffer.from(first.slice(i, i + 3))]);
  await expect(placement(page)).toBeHidden();
  await write(page, kgp("m=0", "/4A="));
  expect((await replies(page)).at(-1)).toContain("OK");
  expect((await pixel(page, 0.1, 0.1))[0]).toBe(255);
});
test("large chunked upload crosses the PTY flow-control window without pending parser deadlock", async ({
  page,
}) => {
  const raw = Buffer.alloc(300 * 300 * 3, 128).toString("base64");
  for (let offset = 0; offset < raw.length; offset += 4096)
    await write(
      page,
      kgp(
        `${offset ? "" : "a=T,i=8,f=24,s=300,v=300,c=8,r=8,C=1,"}m=${offset + 4096 < raw.length ? 1 : 0}`,
        raw.slice(offset, offset + 4096),
      ),
    );
  expect(await pixel(page, 0.1, 0.1)).toEqual([128, 128, 128, 255]);
});
test("PNG and zlib RGB decode; invalid images never get a false OK", async ({
  page,
}) => {
  const png = await page.evaluate(() => {
    const c = document.createElement("canvas");
    c.width = 4;
    c.height = 4;
    const ctx = c.getContext("2d")!;
    ctx.fillStyle = "#00ff00";
    ctx.fillRect(0, 0, 4, 4);
    return c.toDataURL().split(",")[1];
  });
  await write(page, kgp("a=T,f=100,i=4,c=2,r=2,C=1", png));
  expect(await pixel(page, 0.1, 0.1)).toEqual([0, 255, 0, 255]);
  const compressed = deflateSync(Buffer.from([0, 0, 255])).toString("base64");
  await write(page, kgp("a=T,i=4,f=24,s=1,v=1,o=z,c=2,r=2,C=1", compressed));
  expect(await pixel(page, 0.1, 0.1)).toEqual([0, 0, 255, 255]);
  await replies(page);
  await write(page, kgp("a=q,i=5,f=100", red));
  expect((await replies(page))[0]).toContain("EINVAL");
});
test("positive z-index layers alpha-blend and crop source rectangles", async ({
  page,
}) => {
  await write(page, kgp("a=T,i=1,f=24,s=1,v=1,c=2,r=2,C=1,z=1", red));
  await write(page, kgp("a=T,i=2,f=32,s=1,v=1,c=2,r=2,C=1,z=2", "AAD/gA=="));
  const p = await pixel(page, 0.1, 0.1);
  expect(p[0]).toBeCloseTo(127, 0);
  expect(p[2]).toBeCloseTo(128, 0);
  await write(
    page,
    kgp("a=d,d=A") +
      kgp(
        "a=T,i=3,f=24,s=2,v=1,x=1,w=1,c=2,r=2,C=1",
        Buffer.from([255, 0, 0, 0, 255, 0]).toString("base64"),
      ),
  );
  expect(await pixel(page, 0.1, 0.1)).toEqual([0, 255, 0, 255]);
});
test("image numbers allocate distinct IDs and address the newest matching image", async ({
  page,
}) => {
  await write(page, kgp("a=t,I=9,f=24,s=1,v=1", red));
  const a = await replies(page);
  await write(page, kgp("a=t,I=9,f=24,s=1,v=1", green));
  const b = await replies(page);
  expect(a[0]).not.toBe(b[0]);
  await write(page, kgp("a=p,I=9,c=2,r=2,C=1"));
  expect(await pixel(page, 0.1, 0.1)).toEqual([0, 255, 0, 255]);
});
test("Unicode placeholders paint image tiles, inherit coordinates and follow text erase", async ({
  page,
}) => {
  await write(
    page,
    kgp("a=T,i=42,f=24,s=1,v=1,U=1,c=2,r=2,q=2", red) +
      "\x1b[38;5;42m\u{10eeee}\u0305\u0305\u{10eeee}\r\n\u{10eeee}\u030d\u0305\u{10eeee}\x1b[0m",
  );
  await expect(placement(page)).toHaveAttribute("data-tiles", "4");
  expect(await pixel(page, 0.1, 0.1)).toEqual([255, 0, 0, 255]);
  await write(page, "\x1b[1;1H\x1b[2K");
  await expect(placement(page)).toHaveAttribute("data-tiles", "2");
  await write(page, "\x1b[2J");
  await expect(placement(page)).toBeHidden();
});
test("relative placements follow parents and reject cycles; parent deletion cascades", async ({
  page,
}) => {
  await write(
    page,
    kgp("a=T,i=1,p=1,f=24,s=1,v=1,c=1,r=1,C=1", red) +
      kgp("a=T,i=2,p=1,f=24,s=1,v=1,c=1,r=1,C=1,P=1,Q=1,H=3,V=2", green),
  );
  expect(await pixel(page, 3.1, 2.1)).toEqual([0, 255, 0, 255]);
  await write(page, kgp("a=p,i=1,p=1,P=2,Q=1"));
  expect((await replies(page)).at(-1)).toContain("ECYCLE");
  await write(page, kgp("a=d,d=i,i=1"));
  await expect(placement(page)).toBeHidden();
});
test("placeholder padding masks glyphs and preserves palette backgrounds", async ({
  page,
}) => {
  await write(
    page,
    kgp("a=T,i=42,f=24,s=1,v=1,U=1,c=1,r=1,q=2", red) +
      "\x1b[38;5;42m\x1b[48;5;21m\u{10eeee}\u0305\u0305\u{10eeee}\u0305\u030d",
  );
  expect(await pixel(page, 1.1, 0.1)).toEqual([0, 0, 0, 0]);
  expect(
    await page.evaluate(() => window.graphicsHarness.screenPixel(1.1, 0.1)),
  ).toEqual([0, 0, 255, 255]);
  expect(
    await page.evaluate(() => window.graphicsHarness.invisible(1, 0)),
  ).toBe(true);
  await write(page, "\x1b[0m\x1b[1;1H  ");
  expect(
    await page.evaluate(() => window.graphicsHarness.invisible(1, 0)),
  ).toBe(false);
  await expect(placement(page)).toBeHidden();
});
test("all 297 Kitty combining marks consume zero columns, including U+0487", async ({
  page,
}) => {
  await page.evaluate(() => window.graphicsHarness.resize(320, 24));
  const placeholders = DIACRITICS.map((mark) => "\u{10eeee}\u0305" + mark).join(
    "",
  );
  await write(
    page,
    kgp(
      "a=T,i=42,f=24,s=297,v=1,U=1,c=297,r=1,q=2",
      Buffer.alloc(297 * 3, 120).toString("base64"),
    ) +
      "\x1b[38;5;42m" +
      placeholders,
  );
  await expect(placement(page)).toHaveAttribute("data-tiles", "297");
  expect((await page.evaluate(() => window.graphicsHarness.cursor())).x).toBe(
    297,
  );
  await write(page, "\x1b[1;1H" + " ".repeat(297));
  await expect(placement(page)).toBeHidden();
});
test("text erasure preserves standard placements, screen clearing removes them, normal buffer survives alternate screen", async ({
  page,
}) => {
  await write(page, kgp("a=T,i=1,f=24,s=1,v=1,c=2,r=2,C=1", red) + "\x1b[2K");
  expect(await pixel(page, 0.1, 0.1)).toEqual([255, 0, 0, 255]);
  await write(page, "\x1b[?1049h");
  await expect(placement(page)).toBeHidden();
  await write(page, kgp("a=T,i=2,f=24,s=1,v=1,c=2,r=2,C=1", green));
  expect(await pixel(page, 0.1, 0.1)).toEqual([0, 255, 0, 255]);
  await write(page, "\x1b[?1049l");
  expect(await pixel(page, 0.1, 0.1)).toEqual([255, 0, 0, 255]);
  await write(page, "\x1b[2J");
  await expect(placement(page)).toBeHidden();
  await write(page, "\x1b[?1049h");
  await expect(placement(page)).toBeHidden();
});
test("normal-screen images scroll with history and resizing keeps the cell anchor", async ({
  page,
}) => {
  await write(
    page,
    "\x1b[5;6H" +
      kgp("a=T,i=1,f=24,s=1,v=1,c=2,r=2,C=1", red) +
      "\x1b[24;1H\r\n",
  );
  expect(await pixel(page, 5.1, 3.1)).toEqual([255, 0, 0, 255]);
  await page.evaluate(() => window.graphicsHarness.resize(70, 24));
  await write(page, "");
  expect(await pixel(page, 5.1, 3.1)).toEqual([255, 0, 0, 255]);
});
test("animation frames and explicit composition update every placement", async ({
  page,
}) => {
  await write(
    page,
    kgp("a=T,i=7,f=24,s=1,v=1,c=2,r=2,C=1", red) +
      kgp("a=f,i=7,f=24,s=1,v=1,z=80", green) +
      kgp("a=a,i=7,c=2"),
  );
  expect(await pixel(page, 0.1, 0.1)).toEqual([0, 255, 0, 255]);
  await write(page, kgp("a=c,i=7,r=1,c=2"));
  expect(await pixel(page, 0.1, 0.1)).toEqual([255, 0, 0, 255]);
});
test("quiet flags, unsupported media and oversized dimensions return controlled errors", async ({
  page,
}) => {
  await write(page, kgp("a=q,i=33,I=44,s=1,v=1,f=24", red));
  expect((await replies(page))[0]).toContain("i=33;EINVAL");
  await write(page, kgp("a=q,i=1,t=s,f=24,s=1,v=1", red));
  expect((await replies(page))[0]).toContain("ENOTSUP");
  await write(page, kgp("a=q,i=1,f=24,s=1,v=1,q=1", red));
  expect(await replies(page)).toEqual([]);
  await write(page, kgp("a=p,i=123,q=2"));
  expect(await replies(page)).toEqual([]);
  await write(page, kgp("a=T,i=1,s=100000,v=100000", red));
  expect((await replies(page))[0]).toContain("E2BIG");
});
test("SIXEL raster, palette and repeat produce actual pixels and advance cursor", async ({
  page,
}) => {
  await write(
    page,
    '\x1bP0;1q"1;1;24;36#0;2;100;0;0!24~-!24~-!24~-!24~-!24~-!24~\x1b\\',
  );
  const im = await page.evaluate(() => window.graphicsHarness.sixel(0, 0));
  expect(im).toMatchObject({ width: 24, height: 36, pixel: [255, 0, 0, 255] });
  expect(
    (await page.evaluate(() => window.graphicsHarness.cursor())).y,
  ).toBeGreaterThan(0);
  await write(page, "\x1bc");
  expect(await page.evaluate(() => window.graphicsHarness.usage())).toBe(0);
});
test("SIXEL non-scrolling mode and alternate-buffer cleanup", async ({
  page,
}) => {
  await write(
    page,
    '\x1b[?1049h\x1b[?80h\x1b[5;5H\x1bPq"1;1;8;6#1;2;0;100;0!8~\x1b\\',
  );
  expect(
    await page.evaluate(() => window.graphicsHarness.sixel(0, 0)),
  ).toMatchObject({ pixel: [0, 255, 0, 255] });
  expect(await page.evaluate(() => window.graphicsHarness.cursor())).toEqual({
    x: 4,
    y: 4,
  });
  await write(page, "\x1b[?1049l");
  expect(await page.evaluate(() => window.graphicsHarness.usage())).toBe(0);
});
