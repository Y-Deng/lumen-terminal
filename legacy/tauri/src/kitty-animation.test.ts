import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { KittyAnimation } from "./kitty-animation";
describe("Kitty animation clock", () => {
  beforeEach(() =>
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "performance"] }),
  );
  afterEach(() => vi.useRealTimers());
  it("skips gapless root and intermediate frames, holds final frame after a finite loop", () => {
    const a = new KittyAnimation(() => {});
    a.updated(1, -1, true);
    a.updated(2, 50, true);
    a.updated(3, 80, true);
    a.control({ s: "3", v: "2" });
    expect(a.current).toBe(2);
    vi.advanceTimersByTime(50);
    expect(a.current).toBe(3);
    vi.advanceTimersByTime(80);
    expect(a.state).toBe(1);
    expect(a.current).toBe(3);
    expect(vi.getTimerCount()).toBe(0);
  });
  it("loading waits without polling, resumes appended frames, keeps the loop setting", () => {
    const a = new KittyAnimation(() => {});
    a.control({ s: "2", v: "3" });
    expect(vi.getTimerCount()).toBe(0);
    a.updated(1, 40, true);
    expect(a.current).toBe(1);
    vi.advanceTimersByTime(100);
    expect(vi.getTimerCount()).toBe(0);
    a.updated(2, 60, true);
    expect(a.current).toBe(2);
    a.control({ s: "3" });
    expect(a.limit).toBe(3);
    vi.advanceTimersByTime(160);
    expect(a.state).toBe(1);
  });
  it("stops, edits gaps, deletes current and earlier frames without corrupting the current frame", () => {
    const a = new KittyAnimation(() => {});
    a.updated(1, 40, true);
    a.updated(2, 50, true);
    a.updated(3, 60, true);
    a.control({ s: "3", c: "3" });
    a.deleted(1);
    expect(a.current).toBe(1);
    a.deleted(1);
    expect(a.current).toBe(1);
    expect(a.gaps[1]).toBe(60);
    a.control({ s: "1" });
    vi.advanceTimersByTime(500);
    expect(a.current).toBe(1);
    a.control({ r: "2", z: "20", s: "3" });
    vi.advanceTimersByTime(20);
    expect(a.current).toBe(1); // root is gapless and immediately skipped
    a.dispose();
    expect(vi.getTimerCount()).toBe(0);
  });
  it("rejects invalid controls atomically and does not spin on all-gapless frames", () => {
    const a = new KittyAnimation(() => {});
    a.updated(1, -1, true);
    a.control({ s: "3" });
    expect(vi.getTimerCount()).toBe(0);
    expect(() => a.control({ c: "99", r: "1", z: "50" })).toThrow("ENOENT");
    expect(a.gaps[0]).toBe(0);
    expect(() => a.control({ s: "4" })).toThrow("EINVAL");
  });
  it("does not expose a gapless last frame while waiting for a later loading frame", () => {
    const a = new KittyAnimation(() => {});
    a.updated(1, 50, true);
    a.control({ s: "2" });
    expect(a.visible).toBe(1);
    vi.advanceTimersByTime(70);
    a.updated(2, -1, true);
    expect(a.current).toBe(2);
    expect(a.visible).toBe(1);
    expect(vi.getTimerCount()).toBe(0);
    a.updated(3, 50, true);
    expect(a.visible).toBe(3);
    a.dispose();
  });
});
