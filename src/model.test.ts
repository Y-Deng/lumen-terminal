import { describe, expect, it } from "vitest";
import {
  classify,
  inputChunks,
  markdownSource,
  TEXT_LIMIT,
  MEDIA_LIMIT,
} from "./model";
describe("preview boundaries", () => {
  it("classifies case-insensitive extensions", () => {
    expect(classify("FORMULA.TEX", 20)[0]).toBe("latex");
    expect(classify("a.svg", 20)[1]).toBe("image/svg+xml");
  });
  it("rejects active HTML and executable files", () => {
    for (const name of ["a.html", "a.exe", "a.js", "no-extension"])
      expect(() => classify(name, 10)).toThrow();
  });
  it("limits memory for text and media separately", () => {
    expect(() => classify("a.md", TEXT_LIMIT + 1)).toThrow();
    expect(() => classify("a.mp4", MEDIA_LIMIT + 1)).toThrow();
    expect(classify("a.png", MEDIA_LIMIT)[0]).toBe("image");
  });
  it("wraps bare and already delimited math exactly once", () => {
    expect(markdownSource({ kind: "latex", content: "$$x^2$$" })).toBe(
      "$$\nx^2\n$$",
    );
    expect(markdownSource({ kind: "latex", content: "x^2" })).toBe(
      "$$\nx^2\n$$",
    );
  });
  it("does not rewrite markdown content", () => {
    expect(markdownSource({ kind: "markdown", content: "# Hello\n$x$" })).toBe(
      "# Hello\n$x$",
    );
  });
});
describe("terminal input", () => {
  it("preserves surrogate pairs and bytes across chunk boundaries", () => {
    const input = "中文🧪\x1b[1;1R".repeat(20000),
      chunks = inputChunks(input);
    expect(chunks.join("")).toBe(input);
    for (const chunk of chunks) {
      expect(new TextEncoder().encode(chunk).length).toBeLessThanOrEqual(
        64 * 1024,
      );
      expect(chunk).not.toMatch(/^[\uDC00-\uDFFF]|[\uD800-\uDBFF]$/);
    }
  });
  it("ignores empty input", () => expect(inputChunks("")).toEqual([]));
});
