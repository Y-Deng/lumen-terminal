import { describe, it, expect } from "vitest";
import {
  checkSize,
  decodeBase64,
  DIACRITICS,
  inflateBounded,
  parseKitty,
} from "./kitty-protocol";
import { deflateSync } from "node:zlib";
describe("Kitty protocol boundaries", () => {
  it("parses commands without payload and preserves signed layout fields", () => {
    expect(
      parseKitty("a=p,i=4294967295,z=-2147483648,H=-2").command,
    ).toMatchObject({ i: "4294967295", H: "-2" });
  });
  it.each([
    "i=1,I=2",
    "s=-1",
    "i=4294967296",
    "z=2147483648",
    "z=-2147483649",
    "i=NaN",
    "i=1,i=2",
    "i=1,",
    "__proto__=x",
  ])("rejects malformed header %s", (s) =>
    expect(() => parseKitty(s)).toThrow(),
  );
  it("requires valid bounded base64", () => {
    expect([...decodeBase64("/wAA")]).toEqual([255, 0, 0]);
    for (const s of ["!", "AA", "A===", "AAAA=", "AAAA\n"])
      expect(() => decodeBase64(s)).toThrow();
  });
  it("validates dimensions before allocating or decoding PNG", () => {
    expect(() => checkSize(1, 1)).not.toThrow();
    for (const [w, h] of [
      [0, 2],
      [100000, 1],
      [4097, 4097],
    ])
      expect(() => checkSize(w, h)).toThrow();
  });
  it("has the complete 297-entry placeholder alphabet", () => {
    expect(DIACRITICS).toHaveLength(297);
    expect(new Set(DIACRITICS).size).toBe(297);
    expect(DIACRITICS[0]).toBe("\u0305");
  });
  it("inflates zlib and rejects corrupt streams", async () => {
    expect([
      ...(await inflateBounded(
        new Uint8Array(deflateSync(Buffer.from([1, 2, 3]))),
      )),
    ]).toEqual([1, 2, 3]);
    await expect(inflateBounded(new Uint8Array([0, 1, 2]))).rejects.toThrow();
  });
});
