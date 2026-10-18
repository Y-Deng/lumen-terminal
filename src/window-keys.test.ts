import { expect, it } from "vitest";
import { windowKey, type Mode } from "./window-keys";
import {
  paneLayout as reduce,
  initialLayout,
  currentWorkspace,
} from "./pane-layout";
import { tileGeometry, leaves } from "./split-tree";
const key = (
  mode: Mode,
  key: string,
  ctrlKey = false,
  altKey = false,
  shiftKey = false,
) => windowKey(mode, { key, ctrlKey, altKey, shiftKey, metaKey: false });
it("Zellij prefixes toggle modes, Enter/Esc return, plain keys pass only in normal", () => {
  for (const [letter, mode] of Object.entries({
    p: "pane",
    t: "tab",
    n: "resize",
    h: "move",
  })) {
    expect(key("normal", letter, true)?.mode).toBe(mode);
    expect(key(mode as Mode, letter, true)?.mode).toBe("normal");
    expect(key(mode as Mode, "Escape")?.mode).toBe("normal");
    expect(key(mode as Mode, "Enter")?.mode).toBe("normal");
    expect(key(mode as Mode, "q")).toEqual({ mode });
  }
  expect(key("normal", "r")).toBeNull();
});
it("locked mode passes every shortcut except Ctrl G, including legacy app shortcuts", () => {
  expect(key("normal", "g", true)?.mode).toBe("locked");
  expect(key("locked", "g", true)?.mode).toBe("normal");
  for (const k of ["p", "n", "h", "t", "o", "f", "Escape", "Enter"]) {
    expect(key("locked", k, true)).toBeNull();
    expect(key("locked", k, false, true)).toBeNull();
    expect(key("locked", k, true, false, true)).toBeNull();
  }
});
it("IME and AltGraph never become window commands", () => {
  const e = {
    key: "p",
    ctrlKey: true,
    altKey: false,
    shiftKey: false,
    metaKey: false,
  };
  expect(windowKey("pane", { ...e, isComposing: true })).toBeNull();
  expect(
    windowKey("normal", { ...e, getModifierState: () => true }),
  ).toBeNull();
});
it("pane, tab and direct Alt shortcuts map to corresponding actions", () => {
  expect(key("pane", "r")).toEqual({
    mode: "normal",
    command: { type: "new", axis: "x" },
  });
  expect(key("pane", "d")?.command).toEqual({ type: "new", axis: "y" });
  expect(key("pane", "e")?.command).toEqual({ type: "embed" });
  expect(key("pane", "w")?.command).toEqual({ type: "floats" });
  expect(key("normal", "f", false, true)?.command).toEqual({ type: "floats" });
  expect(key("tab", "3")?.command).toEqual({ type: "tab-select", index: 2 });
  expect(key("tab", "n")?.command).toEqual({ type: "tab-new" });
  expect(key("tab", "r")?.command).toEqual({ type: "tab-rename" });
});
it("resize and move stay modal and support upper-case shrink", () => {
  expect(key("resize", "H", false, false, true)).toEqual({
    mode: "resize",
    command: { type: "resize", direction: "left", decrease: true },
  });
  expect(key("move", "ArrowDown")?.command).toEqual({
    type: "move",
    direction: "down",
  });
  expect(key("move", "Tab")?.command).toEqual({
    type: "move",
    backwards: false,
  });
});
const make = () =>
  reduce(
    reduce(reduce(initialLayout, { type: "add", id: "a", floating: false }), {
      type: "add",
      id: "b",
      floating: false,
    }),
    { type: "add", id: "c", floating: false, axis: "y" },
  );
it("directional focus chooses spatial neighbor, move swaps only tile identities", () => {
  let s = make();
  s = reduce(s, { type: "direction", direction: "up" });
  expect(currentWorkspace(s).active).toBe("b");
  s = reduce(s, { type: "direction", direction: "left" });
  expect(currentWorkspace(s).active).toBe("a");
  const panes = s.panes;
  s = reduce(s, { type: "move-active", direction: "right" });
  expect(s.panes).toBe(panes);
  expect(currentWorkspace(s).active).toBe("a");
  expect(leaves(currentWorkspace(s).root)).toEqual(["b", "a", "c"]);
});
it("resize moves nearest matching edge and respects tile minimums", () => {
  let s = make();
  const before = tileGeometry(currentWorkspace(s).root, s.bounds).panes.c;
  s = reduce(s, { type: "resize-active", direction: "up", decrease: false });
  const after = tileGeometry(currentWorkspace(s).root, s.bounds).panes.c;
  expect(after.height).toBeGreaterThan(before.height);
  expect(after.width).toBe(before.width);
  for (let i = 0; i < 200; i++)
    s = reduce(s, {
      type: "resize-active",
      direction: "left",
      decrease: false,
    });
  for (const rect of Object.values(
    tileGeometry(currentWorkspace(s).root, s.bounds).panes,
  )) {
    expect(rect.width).toBeGreaterThanOrEqual(180);
    expect(rect.height).toBeGreaterThanOrEqual(120);
  }
});
it("floating moves/resizes clamp, tab reorder and edge focus preserve panes", () => {
  let s = reduce(make(), { type: "toggle", id: "c" });
  for (let i = 0; i < 90; i++)
    s = reduce(s, { type: "move-active", direction: "left" });
  expect(s.panes.c.rect.x).toBe(0);
  s = reduce(s, { type: "resize-active", decrease: true });
  expect(s.panes.c.rect.width).toBeGreaterThanOrEqual(360);
  const panes = s.panes;
  s = reduce(s, { type: "workspace-add", id: "second" });
  s = reduce(s, { type: "workspace-reorder", backwards: true });
  expect(s.workspaces[0].id).toBe("second");
  s = reduce(s, { type: "direction", direction: "right", orTab: true });
  expect(s.workspace).toBe("main");
  expect(s.panes).toBe(panes);
});
