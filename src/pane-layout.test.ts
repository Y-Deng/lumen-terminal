import { describe, expect, it } from "vitest";
import {
  clampRect,
  gestureRect,
  initialLayout,
  paneLayout,
  currentWorkspace as ws,
  paneVisible,
  type Edge,
  type PaneLayout,
  type LayoutAction,
} from "./pane-layout";
import { leaves, tileGeometry } from "./split-tree";
import { decodeLayout, encodeLayout, mergeLayout } from "./layout-storage";
const bounds = { width: 1000, height: 600 },
  rect = { x: 100, y: 100, width: 500, height: 300 };
const add = (
  s: PaneLayout,
  id: string,
  floating = false,
  axis: "x" | "y" = "x",
) => paneLayout(s, { type: "add", id, floating, axis });
const make = () =>
  add(add(add(initialLayout, "dock"), "one", true), "two", true);
function invariant(s: PaneLayout) {
  const seen: string[] = [];
  for (const w of s.workspaces) {
    const tiles = leaves(w.root);
    seen.push(...tiles, ...w.order);
    for (const id of tiles) {
      expect(s.panes[id].floating).toBe(false);
      expect(s.panes[id].workspace).toBe(w.id);
    }
    for (const id of w.order) {
      expect(s.panes[id].floating).toBe(true);
      expect(s.panes[id].workspace).toBe(w.id);
    }
    const visible = [
      ...(w.zoomed ? [w.zoomed] : tiles),
      ...(w.shown ? w.order : []),
    ];
    expect(
      w.active === "" ? visible.length === 0 : visible.includes(w.active),
    ).toBe(true);
    const g = tileGeometry(w.root, s.bounds);
    for (const r of Object.values(g.panes)) {
      expect(r.width).toBeGreaterThanOrEqual(0);
      expect(r.height).toBeGreaterThanOrEqual(0);
      expect(r.x + r.width).toBeLessThanOrEqual(s.bounds.width + 0.001);
      expect(r.y + r.height).toBeLessThanOrEqual(s.bounds.height + 0.001);
    }
  }
  expect(new Set(seen).size).toBe(seen.length);
  expect(seen.sort()).toEqual(Object.keys(s.panes).sort());
}
describe("native workspace layout", () => {
  it("clamps floating windows in small workspaces", () => {
    expect(clampRect(rect, { width: 240, height: 140 })).toEqual({
      x: 0,
      y: 0,
      width: 240,
      height: 140,
    });
    expect(gestureRect(rect, bounds, 5000, -5000)).toEqual({
      ...rect,
      x: 500,
      y: 0,
    });
  });
  it("resizes eight edges with fixed opposite edges and minimum sizes", () => {
    for (const edge of ["n", "s", "e", "w", "ne", "nw", "se", "sw"] as Edge[]) {
      const next = gestureRect(
        rect,
        bounds,
        edge.includes("w") ? 1000 : -1000,
        edge.includes("n") ? 1000 : -1000,
        edge,
      );
      expect(next.width).toBeGreaterThanOrEqual(360);
      expect(next.height).toBeGreaterThanOrEqual(220);
      if (edge.includes("w"))
        expect(next.x + next.width).toBe(rect.x + rect.width);
      if (edge.includes("n"))
        expect(next.y + next.height).toBe(rect.y + rect.height);
    }
  });
  it("raises floating windows without rearranging tiled siblings", () => {
    const state = paneLayout(make(), { type: "focus", id: "one" });
    expect(ws(state).order).toEqual(["two", "one"]);
    expect(leaves(ws(state).root)).toEqual(["dock"]);
    expect(ws(paneLayout(state, { type: "focus", id: "dock" })).order).toEqual(
      ws(state).order,
    );
  });
  it("hides floats per workspace and keeps their state", () => {
    const before = make(),
      hidden = paneLayout(before, { type: "visibility" });
    expect(hidden.panes).toBe(before.panes);
    expect(ws(hidden).active).toBe("dock");
    expect(paneVisible(hidden, "one")).toBe(false);
    expect(ws(paneLayout(hidden, { type: "focus", id: "one" })).shown).toBe(
      true,
    );
  });
  it("float/dock and maximize preserve floating geometry", () => {
    const before = make(),
      zoomed = paneLayout(before, { type: "maximize", id: "two" });
    expect(zoomed.panes.two.rect).toEqual(before.panes.two.rect);
    expect(zoomed.panes.two.maximized).toBe(true);
    const docked = paneLayout(zoomed, { type: "toggle", id: "two" });
    expect(leaves(ws(docked).root)).toEqual(["dock", "two"]);
    expect(ws(docked).order).toEqual(["one"]);
    expect(docked.panes.two.maximized).toBe(false);
    expect(
      paneLayout(docked, { type: "toggle", id: "two" }).panes.two.rect,
    ).toEqual(before.panes.two.rect);
  });
  it("cycles every visible pane in stable order", () => {
    let state = make();
    const visited = [];
    for (let i = 0; i < 6; i++) {
      state = paneLayout(state, { type: "cycle", backwards: false });
      visited.push(ws(state).active);
    }
    expect(visited).toEqual(["dock", "one", "two", "dock", "one", "two"]);
    expect(
      ws(paneLayout(state, { type: "cycle", backwards: true })).active,
    ).toBe("one");
  });
  it("collapses empty split branches after close", () => {
    let state = add(add(add(initialLayout, "a"), "b"), "c", false, "y");
    state = paneLayout(state, { type: "remove", id: "b" });
    expect(leaves(ws(state).root)).toEqual(["a", "c"]);
    state = paneLayout(state, { type: "remove", id: "a" });
    expect(ws(state).root).toEqual({ type: "leaf", id: "c" });
    invariant(state);
  });
  it("ignores hidden zero-size observations and bounds offscreen floats", () => {
    const state = make();
    expect(
      paneLayout(state, { type: "bounds", bounds: { width: 0, height: 0 } }),
    ).toBe(state);
    expect(
      paneLayout(state, { type: "bounds", bounds: { width: 320, height: 180 } })
        .panes.two.rect,
    ).toEqual({ x: 0, y: 0, width: 320, height: 180 });
  });
  it("nests left/right and up/down splits with no overlap", () => {
    const state = add(add(add(initialLayout, "a"), "b"), "c", false, "y"),
      g = tileGeometry(ws(state).root, bounds);
    expect(g.panes.a.x).toBe(0);
    expect(g.panes.b.x).toBeGreaterThan(g.panes.a.width);
    expect(g.panes.b.x).toBe(g.panes.c.x);
    expect(g.panes.c.y).toBeGreaterThan(g.panes.b.height);
    expect(g.dividers.map((d) => d.axis)).toEqual(["x", "y"]);
    invariant(state);
  });
  it("adjusts only the requested split and clamps ratios", () => {
    let state = add(add(add(initialLayout, "a"), "b"), "c", false, "y");
    const id = tileGeometry(ws(state).root, bounds).dividers[1].id;
    state = paneLayout(state, { type: "ratio", id, ratio: 10 });
    expect(
      tileGeometry(ws(state).root, bounds).dividers.map((d) => d.ratio),
    ).toEqual([0.5, 0.9]);
    expect(paneLayout(state, { type: "ratio", id, ratio: NaN })).toBe(state);
  });
  it("tiled maximize is reversible and focus clears a different zoom target", () => {
    const state = add(add(initialLayout, "a"), "b"),
      zoomed = paneLayout(state, { type: "maximize", id: "a" });
    expect(paneVisible(zoomed, "b")).toBe(false);
    expect(ws(zoomed).root).toEqual(ws(state).root);
    expect(ws(paneLayout(zoomed, { type: "focus", id: "b" })).zoomed).toBe(
      null,
    );
    invariant(paneLayout(zoomed, { type: "visibility" }));
  });
  it("moves the same pane into another workspace without losing its geometry", () => {
    const state = make(),
      tabs = paneLayout(state, { type: "workspace-add", id: "work" });
    const moved = paneLayout(tabs, {
      type: "move",
      id: "one",
      workspace: "work",
    });
    expect(moved.panes.one.rect).toBe(state.panes.one.rect);
    expect(ws(moved).order).toEqual(["one"]);
    expect(paneVisible(moved, "dock")).toBe(false);
    invariant(moved);
  });
  it("closing a workspace removes only its members and leaves an empty last tab", () => {
    let state = paneLayout(make(), { type: "workspace-add", id: "work" });
    state = add(state, "last");
    state = paneLayout(state, { type: "workspace-close", id: "main" });
    expect(Object.keys(state.panes)).toEqual(["last"]);
    state = paneLayout(state, { type: "workspace-close", id: "work" });
    expect(state.workspaces).toHaveLength(1);
    expect(Object.keys(state.panes)).toEqual([]);
    invariant(state);
  });
  it("floating then docking does not create duplicate split identifiers", () => {
    const before = add(add(add(initialLayout, "a"), "b"), "c", false, "y");
    for (const id of ["a", "b", "c"]) {
      // A's sibling is a subtree, not just B: preserve the entire group, even
      // across persistence while floating.
      const floating = decodeLayout(
        encodeLayout(paneLayout(before, { type: "toggle", id })),
        ["powershell"],
      );
      const state = paneLayout(floating, { type: "toggle", id });
      expect(tileGeometry(ws(state).root, bounds).panes).toEqual(
        tileGeometry(ws(before).root, bounds).panes,
      );
      expect(() =>
        decodeLayout(encodeLayout(state), ["powershell"]),
      ).not.toThrow();
      invariant(state);
    }
  });
  it("deterministic mixed operations preserve ownership, visibility and geometry", () => {
    let state = initialLayout,
      seed = 42;
    const random = (n: number) => {
      seed = (seed * 1664525 + 1013904223) >>> 0;
      return seed % n;
    };
    for (let i = 0; i < 250; i++) {
      const id =
        Object.keys(state.panes)[
          random(Object.keys(state.panes).length || 1)
        ] ?? "none";
      const actions: LayoutAction[] = [
        {
          type: "add",
          id: `p${i}`,
          floating: !!random(2),
          axis: random(2) ? "x" : "y",
        },
        { type: "toggle", id },
        { type: "maximize", id },
        { type: "visibility" },
        { type: "remove", id },
        { type: "workspace-add", id: `w${i}` },
        {
          type: "workspace-select",
          id: state.workspaces[random(state.workspaces.length)].id,
        },
        {
          type: "move",
          id,
          workspace: state.workspaces[random(state.workspaces.length)].id,
        },
        {
          type: "bounds",
          bounds: { width: 100 + random(900), height: 80 + random(600) },
        },
      ];
      state = paneLayout(state, actions[random(actions.length)]);
      invariant(state);
      expect(() =>
        decodeLayout(encodeLayout(state), ["powershell"]),
      ).not.toThrow();
    }
  });
});
describe("bounded local layout persistence", () => {
  it("round-trips nested trees, tabs, ratios, floats and profiles", () => {
    let state = add(add(initialLayout, "a"), "b", false, "y");
    state = paneLayout(state, { type: "workspace-add", id: "work" });
    state = add(state, "c", true);
    state = paneLayout(state, {
      type: "workspace-rename",
      id: "work",
      name: "编辑",
    });
    expect(decodeLayout(encodeLayout(state), ["powershell"])).toEqual(state);
    expect(encodeLayout(state)).not.toMatch(/command|password|history|pid/i);
  });
  it("rejects malformed, oversized, duplicate, orphaned and unavailable-profile data", () => {
    const good = JSON.parse(encodeLayout(make()));
    for (const source of [
      "{",
      "x".repeat(65537),
      JSON.stringify({ ...good, version: 9 }),
      JSON.stringify({
        ...good,
        panes: { ...good.panes, orphan: good.panes.dock },
      }),
      JSON.stringify({
        ...good,
        workspaces: [good.workspaces[0], good.workspaces[0]],
      }),
    ])
      expect(() => decodeLayout(source, ["powershell"])).toThrow();
    expect(() => decodeLayout(JSON.stringify(good), ["cmd"])).toThrow(/不可用/);
    good.workspaces[0].order.push("one");
    expect(() => decodeLayout(JSON.stringify(good), ["powershell"])).toThrow();
  });
  it("reuses matching pane identities and preserves extra live panes as floats", () => {
    const saved = add(initialLayout, "a"),
      live = add(saved, "b");
    const next = mergeLayout(saved, live);
    expect(Object.keys(next.panes)).toEqual(["a", "b"]);
    expect(next.panes.b.floating).toBe(true);
    invariant(next);
  });
  it("refuses over-limit or changed-profile restores atomically", () => {
    const saved = make(),
      live = {
        ...make(),
        panes: {
          ...make().panes,
          dock: { ...make().panes.dock, profile: "cmd" },
        },
      };
    expect(() => mergeLayout(saved, live)).toThrow(/冲突/);
    let full = initialLayout;
    for (let i = 0; i < 8; i++) full = add(full, `p${i}`);
    expect(() => mergeLayout(saved, full)).toThrow(/8/);
    expect(Object.keys(full.panes)).toHaveLength(8);
  });
});
