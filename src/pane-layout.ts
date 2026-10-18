import {
  changeRatio,
  dockAnchor,
  insertLeaf,
  leaves,
  removeLeaf,
  type Axis,
  type DockAnchor,
  type Tile,
} from "./split-tree";
import { neighbor, resizeTile, swapLeaves } from "./window-navigation";
import type { Direction } from "./window-keys";
export interface Rect {
  x: number;
  y: number;
  width: number;
  height: number;
}
export interface Bounds {
  width: number;
  height: number;
}
export type Edge = "n" | "s" | "e" | "w" | "ne" | "nw" | "se" | "sw";
export interface Pane {
  floating: boolean;
  rect: Rect;
  maximized: boolean;
  workspace: string;
  profile: string;
  dock?: DockAnchor;
}
export interface Workspace {
  id: string;
  name: string;
  root: Tile | null;
  active: string;
  order: string[];
  shown: boolean;
  zoomed: string | null;
}
export interface PaneLayout {
  panes: Record<string, Pane>;
  workspaces: Workspace[];
  workspace: string;
  bounds: Bounds;
}
export const MAX_PANES = 8,
  MAX_WORKSPACES = 8;
export const emptyWorkspace = (id: string, name: string): Workspace => ({
  id,
  name,
  root: null,
  active: "",
  order: [],
  shown: true,
  zoomed: null,
});
export const initialLayout: PaneLayout = {
  panes: {},
  workspaces: [emptyWorkspace("main", "工作区 1")],
  workspace: "main",
  bounds: { width: 1000, height: 600 },
};
export const currentWorkspace = (s: PaneLayout) =>
  s.workspaces.find((w) => w.id === s.workspace)!;
export function paneVisible(s: PaneLayout, id: string): boolean {
  const pane = s.panes[id],
    w = currentWorkspace(s);
  return (
    !!pane &&
    pane.workspace === w.id &&
    (pane.floating ? w.shown : !w.zoomed || w.zoomed === id)
  );
}
export function clampRect(rect: Rect, bounds: Bounds): Rect {
  const width = Math.min(
    bounds.width,
    Math.max(Math.min(360, bounds.width), rect.width),
  );
  const height = Math.min(
    bounds.height,
    Math.max(Math.min(220, bounds.height), rect.height),
  );
  return {
    width,
    height,
    x: Math.max(0, Math.min(bounds.width - width, rect.x)),
    y: Math.max(0, Math.min(bounds.height - height, rect.y)),
  };
}
export function gestureRect(
  rect: Rect,
  bounds: Bounds,
  dx: number,
  dy: number,
  edge?: Edge,
): Rect {
  if (!edge)
    return clampRect({ ...rect, x: rect.x + dx, y: rect.y + dy }, bounds);
  let left = rect.x,
    top = rect.y,
    right = rect.x + rect.width,
    bottom = rect.y + rect.height;
  const minW = Math.min(360, bounds.width),
    minH = Math.min(220, bounds.height);
  if (edge.includes("w")) left = Math.max(0, Math.min(right - minW, left + dx));
  if (edge.includes("e"))
    right = Math.min(bounds.width, Math.max(left + minW, right + dx));
  if (edge.includes("n")) top = Math.max(0, Math.min(bottom - minH, top + dy));
  if (edge.includes("s"))
    bottom = Math.min(bounds.height, Math.max(top + minH, bottom + dy));
  return clampRect(
    { x: left, y: top, width: right - left, height: bottom - top },
    bounds,
  );
}

export type LayoutAction =
  | {
      type: "add";
      id: string;
      floating: boolean;
      profile?: string;
      axis?: Axis;
    }
  | { type: "focus" | "toggle" | "maximize" | "remove"; id: string }
  | { type: "visibility" }
  | { type: "cycle"; backwards: boolean }
  | { type: "direction"; direction: Direction; orTab?: boolean }
  | { type: "resize-active"; direction?: Direction; decrease: boolean }
  | { type: "move-active"; direction?: Direction; backwards?: boolean }
  | { type: "workspace-cycle" | "workspace-reorder"; backwards: boolean }
  | { type: "bounds"; bounds: Bounds }
  | { type: "rect"; id: string; rect: Rect }
  | { type: "ratio"; id: string; ratio: number }
  | { type: "workspace-add"; id: string }
  | { type: "workspace-select" | "workspace-close"; id: string }
  | { type: "workspace-rename"; id: string; name: string }
  | { type: "move"; id: string; workspace: string }
  | { type: "restore"; layout: PaneLayout };

function updateWorkspace(
  s: PaneLayout,
  id: string,
  fn: (w: Workspace) => Workspace,
): PaneLayout {
  return {
    ...s,
    workspaces: s.workspaces.map((w) => (w.id === id ? fn(w) : w)),
  };
}
function fallback(w: Workspace): string {
  return (
    (w.shown ? w.order.at(-1) : undefined) ??
    w.zoomed ??
    leaves(w.root).at(-1) ??
    ""
  );
}
function detach(w: Workspace, id: string): Workspace {
  const next = {
    ...w,
    root: removeLeaf(w.root, id),
    order: w.order.filter((key) => key !== id),
    zoomed: w.zoomed === id ? null : w.zoomed,
  };
  return { ...next, active: next.active === id ? fallback(next) : next.active };
}
function focus(s: PaneLayout, id: string): PaneLayout {
  const pane = s.panes[id];
  if (!pane) return s;
  return updateWorkspace(
    { ...s, workspace: pane.workspace },
    pane.workspace,
    (w) => ({
      ...w,
      active: id,
      shown: pane.floating ? true : w.shown,
      zoomed: !pane.floating && w.zoomed !== id ? null : w.zoomed,
      order: pane.floating
        ? [...w.order.filter((key) => key !== id), id]
        : w.order,
    }),
  );
}
export function paneLayout(s: PaneLayout, a: LayoutAction): PaneLayout {
  const w = currentWorkspace(s);
  switch (a.type) {
    case "direction": {
      const target = neighbor(s, a.direction);
      return target
        ? focus(s, target)
        : a.orTab
          ? paneLayout(s, {
              type: "workspace-cycle",
              backwards: a.direction === "left",
            })
          : s;
    }
    case "workspace-cycle": {
      const index = s.workspaces.findIndex((item) => item.id === w.id);
      return {
        ...s,
        workspace:
          s.workspaces[
            (index + (a.backwards ? -1 : 1) + s.workspaces.length) %
              s.workspaces.length
          ].id,
      };
    }
    case "workspace-reorder": {
      const index = s.workspaces.findIndex((item) => item.id === w.id),
        next = index + (a.backwards ? -1 : 1);
      if (next < 0 || next >= s.workspaces.length) return s;
      const workspaces = [...s.workspaces];
      [workspaces[index], workspaces[next]] = [
        workspaces[next],
        workspaces[index],
      ];
      return { ...s, workspaces };
    }
    case "resize-active": {
      const pane = s.panes[w.active];
      if (!pane || pane.maximized || w.zoomed === w.active) return s;
      if (!pane.floating)
        return updateWorkspace(s, w.id, (item) => ({
          ...item,
          root: resizeTile(item.root, item.active, a.direction, a.decrease),
        }));
      const edge = ({ left: "w", right: "e", up: "n", down: "s" } as const)[
        a.direction ?? "right"
      ];
      const amount = (a.decrease ? -1 : 1) * 24;
      return paneLayout(s, {
        type: "rect",
        id: w.active,
        rect: gestureRect(
          pane.rect,
          s.bounds,
          a.direction === "left" ? -amount : amount,
          a.direction === "up" ? -amount : amount,
          a.direction ? edge : "se",
        ),
      });
    }
    case "move-active": {
      const pane = s.panes[w.active];
      if (!pane) return s;
      if (pane.floating) {
        if (pane.maximized) return s;
        const direction = a.direction ?? (a.backwards ? "left" : "right");
        return paneLayout(s, {
          type: "rect",
          id: w.active,
          rect: gestureRect(
            pane.rect,
            s.bounds,
            direction === "left" ? -24 : direction === "right" ? 24 : 0,
            direction === "up" ? -24 : direction === "down" ? 24 : 0,
          ),
        });
      }
      const ids = leaves(w.root),
        index = ids.indexOf(w.active);
      const target = a.direction
        ? neighbor(s, a.direction)
        : ids[(index + (a.backwards ? -1 : 1) + ids.length) % ids.length];
      return !target
        ? s
        : updateWorkspace(s, w.id, (item) => ({
            ...item,
            root: swapLeaves(item.root, w.active, target),
          }));
    }
    case "add": {
      if (s.panes[a.id] || Object.keys(s.panes).length >= MAX_PANES) return s;
      const index = Object.keys(s.panes).length;
      const rect = clampRect(
        {
          x: 28 + index * 24,
          y: 24 + index * 20,
          width: Math.min(720, s.bounds.width * 0.78),
          height: Math.min(480, s.bounds.height * 0.8),
        },
        s.bounds,
      );
      const next = {
        ...s,
        panes: {
          ...s.panes,
          [a.id]: {
            floating: a.floating,
            rect,
            maximized: false,
            workspace: w.id,
            profile: a.profile ?? "powershell",
          },
        },
      };
      return focus(
        a.floating
          ? next
          : updateWorkspace(next, w.id, (item) => ({
              ...item,
              root: insertLeaf(item.root, a.id, item.active, a.axis),
              zoomed: null,
            })),
        a.id,
      );
    }
    case "focus":
      return focus(s, a.id);
    case "toggle": {
      const pane = s.panes[a.id];
      if (!pane) return s;
      const owner = s.workspaces.find((item) => item.id === pane.workspace)!;
      const floating = !pane.floating;
      const dock = floating ? dockAnchor(owner.root, a.id) : pane.dock;
      const next = {
        ...s,
        panes: {
          ...s.panes,
          [a.id]: { ...pane, floating, maximized: false, dock },
        },
      };
      return focus(
        updateWorkspace(next, owner.id, (item) =>
          floating
            ? detach(item, a.id)
            : {
                ...item,
                order: item.order.filter((key) => key !== a.id),
                zoomed: null,
                root: insertLeaf(
                  item.root,
                  a.id,
                  dock?.target ?? item.active,
                  dock?.axis,
                  dock?.before,
                  dock?.ratio,
                  dock?.neighbors,
                ),
              },
        ),
        a.id,
      );
    }
    case "maximize": {
      const pane = s.panes[a.id];
      if (!pane) return s;
      return focus(
        pane.floating
          ? {
              ...s,
              panes: {
                ...s.panes,
                [a.id]: { ...pane, maximized: !pane.maximized },
              },
            }
          : updateWorkspace(s, pane.workspace, (item) => ({
              ...item,
              zoomed: item.zoomed === a.id ? null : a.id,
            })),
        a.id,
      );
    }
    case "rect": {
      const pane = s.panes[a.id];
      if (!pane?.floating) return s;
      return {
        ...s,
        panes: {
          ...s.panes,
          [a.id]: { ...pane, rect: clampRect(a.rect, s.bounds) },
        },
      };
    }
    case "bounds": {
      if (
        a.bounds.width <= 0 ||
        a.bounds.height <= 0 ||
        !Number.isFinite(a.bounds.width + a.bounds.height)
      )
        return s;
      if (
        s.bounds.width === a.bounds.width &&
        s.bounds.height === a.bounds.height
      )
        return s;
      return {
        ...s,
        bounds: a.bounds,
        panes: Object.fromEntries(
          Object.entries(s.panes).map(([id, pane]) => [
            id,
            { ...pane, rect: clampRect(pane.rect, a.bounds) },
          ]),
        ),
      };
    }
    case "ratio":
      return !Number.isFinite(a.ratio)
        ? s
        : updateWorkspace(s, w.id, (item) => ({
            ...item,
            root: changeRatio(item.root, a.id, a.ratio),
          }));
    case "visibility":
      return updateWorkspace(s, w.id, (item) => {
        const next = { ...item, shown: !item.shown };
        return {
          ...next,
          active: next.shown
            ? fallback(next)
            : (item.zoomed ?? leaves(item.root).at(-1) ?? ""),
        };
      });
    case "cycle": {
      const visible = Object.keys(s.panes).filter((id) => paneVisible(s, id));
      if (!visible.length) return s;
      return focus(
        s,
        visible[
          (visible.indexOf(w.active) +
            (a.backwards ? -1 : 1) +
            visible.length) %
            visible.length
        ],
      );
    }
    case "remove": {
      const pane = s.panes[a.id];
      if (!pane) return s;
      const panes = { ...s.panes };
      delete panes[a.id];
      return updateWorkspace({ ...s, panes }, pane.workspace, (item) =>
        detach(item, a.id),
      );
    }
    case "workspace-add": {
      let ordinal = 1;
      while (s.workspaces.some((item) => item.name === `工作区 ${ordinal}`))
        ordinal++;
      return s.workspaces.length >= MAX_WORKSPACES ||
        s.workspaces.some((item) => item.id === a.id)
        ? s
        : {
            ...s,
            workspace: a.id,
            workspaces: [
              ...s.workspaces,
              emptyWorkspace(a.id, `工作区 ${ordinal}`),
            ],
          };
    }
    case "workspace-select":
      return s.workspaces.some((item) => item.id === a.id)
        ? { ...s, workspace: a.id }
        : s;
    case "workspace-rename":
      return !a.name.trim()
        ? s
        : updateWorkspace(s, a.id, (item) => ({
            ...item,
            name: a.name.trim().slice(0, 40),
          }));
    case "workspace-close": {
      if (!s.workspaces.some((item) => item.id === a.id)) return s;
      const workspaces = s.workspaces.filter((item) => item.id !== a.id);
      if (!workspaces.length)
        workspaces.push(emptyWorkspace("main", "工作区 1"));
      return {
        ...s,
        panes: Object.fromEntries(
          Object.entries(s.panes).filter(([, pane]) => pane.workspace !== a.id),
        ),
        workspaces,
        workspace: s.workspace === a.id ? workspaces.at(-1)!.id : s.workspace,
      };
    }
    case "move": {
      const pane = s.panes[a.id];
      if (
        !pane ||
        pane.workspace === a.workspace ||
        !s.workspaces.some((item) => item.id === a.workspace)
      )
        return s;
      let next = updateWorkspace(s, pane.workspace, (item) =>
        detach(item, a.id),
      );
      next = {
        ...next,
        panes: {
          ...next.panes,
          [a.id]: {
            ...pane,
            workspace: a.workspace,
            maximized: false,
            dock: undefined,
          },
        },
      };
      if (!pane.floating)
        next = updateWorkspace(next, a.workspace, (item) => ({
          ...item,
          root: insertLeaf(item.root, a.id, item.active),
          zoomed: null,
        }));
      return focus(next, a.id);
    }
    case "restore":
      return paneLayout(a.layout, { type: "bounds", bounds: s.bounds });
  }
}
