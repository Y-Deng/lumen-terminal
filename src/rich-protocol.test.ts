import { describe, it, expect } from "vitest";
import { decodeRichFrame } from "./rich-protocol";
const frame = {
  v: 1,
  owner: "nvim",
  cols: 80,
  rows: 24,
  items: [
    {
      id: "one",
      kind: "math",
      row: 2,
      col: 4,
      width: 70,
      height: 5,
      source: "\\frac{中文}{b}",
    },
  ],
  background: "#14181b",
  foreground: "#d6dedc",
};
const packet = (value: unknown) =>
  "lumen;" + Buffer.from(JSON.stringify(value)).toString("base64");
describe("rich terminal protocol", () => {
  it("preserves math and UTF-8 text", () =>
    expect(decodeRichFrame(packet(frame))?.items[0].source).toBe(
      "\\frac{中文}{b}",
    ));
  it("accepts an explicit empty frame to clear the viewport", () =>
    expect(decodeRichFrame(packet({ ...frame, items: [] }))?.items).toEqual(
      [],
    ));
  it("rejects unknown terminal messages and malformed base64", () => {
    expect(decodeRichFrame("notify;anything")).toBeNull();
    expect(decodeRichFrame("lumen;%%%%")).toBeNull();
  });
  it("rejects items outside the terminal grid", () => {
    expect(
      decodeRichFrame(
        packet({ ...frame, items: [{ ...frame.items[0], row: 23 }] }),
      ),
    ).toBeNull();
  });
  it("bounds packets, math and item count", () => {
    expect(decodeRichFrame("lumen;" + "A".repeat(1500000))).toBeNull();
    expect(
      decodeRichFrame(
        packet({ ...frame, items: Array(25).fill(frame.items[0]) }),
      ),
    ).toBeNull();
    expect(
      decodeRichFrame(
        packet({
          ...frame,
          items: [{ ...frame.items[0], source: "x".repeat(8193) }],
        }),
      ),
    ).toBeNull();
  });
  it("never accepts HTML or external URLs as image data", () => {
    const item = {
      ...frame.items[0],
      kind: "image",
      mime: "text/html",
      data: "aGVsbG8=",
    };
    expect(decodeRichFrame(packet({ ...frame, items: [item] }))).toBeNull();
    expect(
      decodeRichFrame(
        packet({
          ...frame,
          items: [
            { ...item, mime: "image/png", data: "https://example.com/img" },
          ],
        }),
      ),
    ).toBeNull();
  });
  it("sanitizes colors instead of interpolating CSS", () => {
    expect(
      decodeRichFrame(
        packet({ ...frame, background: "url(https://example.com)" }),
      )?.background,
    ).toBe("#14181b");
  });
});
