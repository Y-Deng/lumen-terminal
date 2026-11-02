import { test, expect, type Page } from "@playwright/test";
const kgp = (header: string, payload?: string) =>
  `\x1b_G${header}${payload === undefined ? "" : ";" + payload}\x1b\\`;
const write = (p: Page, text: string) =>
  p.evaluate((text) => window.graphicsHarness.write(text), text);
const pixel = (p: Page, x: number, y: number) =>
  p.evaluate(([x, y]) => window.graphicsHarness.pixel(x, y), [x, y]);
const replies = (p: Page) => p.evaluate(() => window.graphicsHarness.replies());
const parent = kgp("a=T,i=42,p=1,U=1,f=32,s=1,v=1,c=1,r=1,q=2", "AAAAAA==");
const anchor = "\x1b[38;5;42m\x1b[58;5;1m\u{10eeee}\u0305\u0305\x1b[0m";
test.beforeEach(async ({ page }) => {
  await page.goto("/tests/graphics-harness.html?webgl");
  await page.waitForFunction(() => !!window.graphicsHarness);
});
test("SIXEL opt-out removes its capability and decoder without disabling Kitty", async ({
  page,
}) => {
  await page.goto("/tests/graphics-harness.html?webgl&noSixel");
  await page.waitForFunction(() => !!window.graphicsHarness);
  await write(page, "\x1b[c" + kgp("a=q,i=99,f=24,s=1,v=1", "/wAA"));
  const responses = await replies(page);
  const da = responses.find((r) => r.startsWith("\x1b[?"))!;
  expect(da).toBeTruthy();
  expect(da.slice(3, -1).split(";")).not.toContain("4");
  expect(responses.some((r) => r.includes("i=99;OK"))).toBe(true);
  await write(page, '\x1bP0;1q"1;1;2;6#1;2;100;0;0#1~~\x1b\\');
  expect(await page.evaluate(() => window.graphicsHarness.usage())).toBe(0);
  await write(page, kgp("a=T,i=42,f=24,s=1,v=1,c=2,r=2,C=1", "/wAA"));
  expect(await pixel(page, 0.5, 0.5)).toEqual([255, 0, 0, 255]);
});
test("relative child remains visible when its virtual parent enters scrollback; history restore and delete work", async ({
  page,
}) => {
  await write(
    page,
    parent +
      anchor +
      kgp("a=T,i=7,p=1,f=24,s=1,v=1,c=2,r=2,P=42,Q=1,V=4,H=2", "/wAA"),
  );
  expect(await pixel(page, 2.1, 4.1)).toEqual([255, 0, 0, 255]);
  await write(page, "\x1b[24;1H\n\n");
  expect(await pixel(page, 2.1, 2.1)).toEqual([255, 0, 0, 255]);
  await page.evaluate(() => window.graphicsHarness.scroll(-2));
  await write(page, "");
  expect(await pixel(page, 2.1, 4.1)).toEqual([255, 0, 0, 255]);
  await page.evaluate(() => window.graphicsHarness.scroll(2));
  await write(page, kgp("a=d,d=p,x=3,y=3"));
  expect(await pixel(page, 2.1, 2.1)).toEqual([0, 0, 0, 0]);
  await write(page, kgp("a=p,i=7,p=1,P=42,Q=1,H=2,V=4,c=2,r=2"));
  expect((await replies(page)).at(-1)).toContain("OK");
  await write(page, kgp("a=d,d=I,i=42") + kgp("a=p,i=7"));
  expect((await replies(page)).at(-1)).toContain("ENOENT");
});
test("relative virtual origin is minimum across real placeholders, including ones above viewport", async ({
  page,
}) => {
  await write(
    page,
    parent +
      "\x1b[1;10H" +
      anchor +
      "\x1b[4;2H" +
      anchor +
      kgp("a=T,i=7,f=24,s=1,v=1,c=1,r=1,P=42,Q=1,V=4", "AP8A"),
  );
  expect(await pixel(page, 1.1, 4.1)).toEqual([0, 255, 0, 255]);
  await write(page, "\x1b[24;1H\n\n");
  expect(await pixel(page, 1.1, 2.1)).toEqual([0, 255, 0, 255]);
});
test("reparenting a live subtree cannot bypass the 32-link depth limit", async ({
  page,
}) => {
  let commands = kgp("a=T,i=1,p=1,f=24,s=1,v=1,C=1", "/wAA");
  for (let id = 2; id <= 32; id++)
    commands += kgp(`a=T,i=${id},p=1,f=24,s=1,v=1,P=${id - 1},Q=1`, "AP8A");
  commands += kgp("a=T,i=100,p=1,f=24,s=1,v=1,C=1", "AAD/");
  commands += kgp("a=T,i=101,p=1,f=24,s=1,v=1,P=100,Q=1", "AAD/");
  await write(page, commands);
  expect((await replies(page)).every((r) => r.includes("OK"))).toBe(true);
  await write(page, kgp("a=p,i=1,p=1,P=101,Q=1"));
  expect((await replies(page)).at(-1)).toContain("ETOODEEP");
  await write(page, kgp("a=p,i=1,p=1,P=32,Q=1"));
  expect((await replies(page)).at(-1)).toContain("ECYCLE");
});
test("coordinate deletion does not hit permanently clipped rows", async ({
  page,
}) => {
  await write(
    page,
    "\x1b[?1049h\x1b[4;1H" +
      kgp(
        "a=T,i=1,p=1,f=24,s=1,v=8,c=2,r=4,C=1",
        Buffer.from(Array(8).fill([255, 0, 0]).flat()).toString("base64"),
      ) +
      "\x1b[3;8r\x1b[8;1H\n\n",
  );
  expect(await pixel(page, 0.1, 2.1)).toEqual([255, 0, 0, 255]);
  await write(page, kgp("a=d,d=y,y=2"));
  expect(await pixel(page, 0.1, 2.1)).toEqual([255, 0, 0, 255]);
  await write(page, kgp("a=d,d=y,y=3"));
  expect(await pixel(page, 0.1, 2.1)).toEqual([0, 0, 0, 0]);
});
test("SIXEL first packet waits for a cold asynchronous decoder instead of disappearing", async ({
  page,
}) => {
  await page.addInitScript(() => {
    const original = WebAssembly.instantiate;
    WebAssembly.instantiate = (async (...args: Parameters<typeof original>) => {
      await new Promise((resolve) => setTimeout(resolve, 500));
      return original(...args);
    }) as typeof original;
  });
  await page.goto("/tests/graphics-harness.html");
  await page.waitForFunction(() => !!window.graphicsHarness);
  await write(page, '\x1bP0;1q"1;1;8;6#0;2;100;0;0!8~\x1b\\');
  expect(
    await page.evaluate(() => window.graphicsHarness.sixel(0, 0)),
  ).toMatchObject({ pixel: [255, 0, 0, 255] });
});
