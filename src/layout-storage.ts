import {
  clampRect,
  currentWorkspace,
  MAX_PANES,
  MAX_WORKSPACES,
  type Pane,
  type PaneLayout,
  type Workspace,
} from "./pane-layout";
import { leaves, type Tile, type DockAnchor } from "./split-tree";
export const LAYOUT_STORAGE_KEY = "lumen.workspace-layout.v1";
const fail = (): never => {
  throw new Error("保存的布局无效或不兼容；没有修改正在运行的会话。");
};
function object(value: unknown): Record<string, unknown> {
  if (!value || typeof value !== "object" || Array.isArray(value))
    return fail();
  return value as Record<string, unknown>;
}
function array(value: unknown): unknown[] {
  return Array.isArray(value) ? value : fail();
}
function id(value: unknown): string {
  return typeof value === "string" &&
    /^[a-zA-Z0-9_-]{1,100}$/.test(value) &&
    !["__proto__", "prototype", "constructor"].includes(value)
    ? value
    : fail();
}
function number(value: unknown, min: number, max: number): number {
  return typeof value === "number" &&
    Number.isFinite(value) &&
    value >= min &&
    value <= max
    ? value
    : fail();
}
function bool(value: unknown): boolean {
  return typeof value === "boolean" ? value : fail();
}

// Only a bounded layout schema is persisted: no command strings, PTY IDs,
// terminal output, editor contents, environment variables or image bytes.
export function encodeLayout(layout: PaneLayout): string {
  return JSON.stringify({
    version: 1,
    bounds: layout.bounds,
    workspace: layout.workspace,
    workspaces: layout.workspaces,
    panes: layout.panes,
  });
}
export function decodeLayout(
  source: string,
  profiles: readonly string[],
): PaneLayout {
  if (source.length > 65536) return fail();
  let parsed: unknown;
  try {
    parsed = JSON.parse(source);
  } catch {
    return fail();
  }
  const raw = object(parsed);
  if (raw.version !== 1) return fail();
  const boundsRaw = object(raw.bounds);
  const bounds = {
    width: number(boundsRaw.width, 1, 100000),
    height: number(boundsRaw.height, 1, 100000),
  };
  const entries = Object.entries(object(raw.panes));
  if (entries.length > MAX_PANES) return fail();
  const panes: Record<string, Pane> = Object.fromEntries(
    entries.map(([key, value]) => {
      id(key);
      const pane = object(value),
        rect = object(pane.rect),
        profile = id(pane.profile);
      if (!profiles.includes(profile))
        throw new Error(`保存的布局需要当前不可用的 Shell 配置：${profile}`);
      let dock: DockAnchor | undefined;
      if (pane.dock !== undefined) {
        const value = object(pane.dock);
        if (value.axis !== "x" && value.axis !== "y") return fail();
        const neighbors =
          value.neighbors === undefined
            ? undefined
            : array(value.neighbors).map(id);
        if (
          neighbors &&
          (neighbors.length > MAX_PANES ||
            new Set(neighbors).size !== neighbors.length)
        )
          return fail();
        dock = {
          target: id(value.target),
          axis: value.axis,
          before: bool(value.before),
          ratio: number(value.ratio, 0.1, 0.9),
          ...(neighbors ? { neighbors } : {}),
        };
      }
      return [
        key,
        {
          workspace: id(pane.workspace),
          profile,
          floating: bool(pane.floating),
          maximized: bool(pane.maximized),
          ...(dock ? { dock } : {}),
          rect: clampRect(
            {
              x: number(rect.x, 0, 100000),
              y: number(rect.y, 0, 100000),
              width: number(rect.width, 1, 100000),
              height: number(rect.height, 1, 100000),
            },
            bounds,
          ),
        },
      ];
    }),
  );
  const workspaceRaw = array(raw.workspaces);
  if (!workspaceRaw.length || workspaceRaw.length > MAX_WORKSPACES)
    return fail();
  const used = new Set<string>(),
    splits = new Set<string>(),
    workspaceIds = new Set<string>();
  function parseTree(
    value: unknown,
    workspace: string,
    depth = 0,
  ): Tile | null {
    if (value === null) return null;
    if (depth > MAX_PANES) return fail();
    const node = object(value),
      key = id(node.id);
    if (node.type === "leaf") {
      if (
        !panes[key] ||
        panes[key].floating ||
        panes[key].workspace !== workspace ||
        used.has(key)
      )
        return fail();
      used.add(key);
      return { type: "leaf", id: key };
    }
    if (
      node.type !== "split" ||
      splits.has(key) ||
      (node.axis !== "x" && node.axis !== "y")
    )
      return fail();
    splits.add(key);
    const first = parseTree(node.first, workspace, depth + 1),
      second = parseTree(node.second, workspace, depth + 1);
    if (!first || !second) return fail();
    return {
      type: "split",
      id: key,
      axis: node.axis,
      ratio: number(node.ratio, 0.1, 0.9),
      first,
      second,
    };
  }
  const workspaces: Workspace[] = workspaceRaw.map((value) => {
    const item = object(value),
      key = id(item.id);
    if (
      workspaceIds.has(key) ||
      typeof item.name !== "string" ||
      !item.name.trim() ||
      item.name.length > 40
    )
      return fail();
    workspaceIds.add(key);
    splits.clear(); // Split identifiers are scoped to a workspace, unlike pane IDs.
    const root = parseTree(item.root, key),
      shown = bool(item.shown);
    const order = array(item.order).map((value) => {
      const paneId = id(value);
      if (
        !panes[paneId]?.floating ||
        panes[paneId].workspace !== key ||
        used.has(paneId)
      )
        return fail();
      used.add(paneId);
      return paneId;
    });
    const zoomed = item.zoomed === null ? null : id(item.zoomed);
    if (zoomed && !leaves(root).includes(zoomed)) return fail();
    const visible = [
      ...(zoomed ? [zoomed] : leaves(root)),
      ...(shown ? order : []),
    ];
    const active =
      typeof item.active === "string" && visible.includes(item.active)
        ? item.active
        : (visible.at(-1) ?? "");
    return {
      id: key,
      name: item.name.trim(),
      root,
      shown,
      order,
      zoomed,
      active,
    };
  });
  if (used.size !== entries.length || !workspaceIds.has(id(raw.workspace)))
    return fail();
  return { panes, bounds, workspaces, workspace: id(raw.workspace) };
}

// Loading a layout never implicitly terminates a live PTY. Extra live panes are
// retained as floats in the selected workspace; missing panes are started by App.
export function mergeLayout(saved: PaneLayout, live: PaneLayout): PaneLayout {
  const all = new Set([
    ...Object.keys(saved.panes),
    ...Object.keys(live.panes),
  ]);
  if (all.size > MAX_PANES)
    throw new Error(
      "恢复布局后会超过 8 个会话。请手动关闭不需要的会话再恢复；当前会话未改变。",
    );
  for (const [key, pane] of Object.entries(saved.panes))
    if (live.panes[key] && live.panes[key].profile !== pane.profile)
      throw new Error("布局的会话标识与运行配置冲突；当前会话未改变。");
  const next = structuredClone(saved),
    w = currentWorkspace(next);
  for (const [key, pane] of Object.entries(live.panes))
    if (!next.panes[key]) {
      next.panes[key] = {
        ...pane,
        workspace: w.id,
        floating: true,
        maximized: false,
        dock: undefined,
      };
      w.order.push(key);
      w.shown = true;
      if (!w.active) w.active = key;
    }
  next.bounds = live.bounds;
  for (const pane of Object.values(next.panes))
    pane.rect = clampRect(pane.rect, live.bounds);
  return next;
}
