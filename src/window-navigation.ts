import type { PaneLayout, Rect } from "./pane-layout";
import { leaves, tileGeometry, type Tile } from "./split-tree";
import type { Direction } from "./window-keys";

export function neighbor(
  s: PaneLayout,
  direction: Direction,
): string | undefined {
  const w = s.workspaces.find((item) => item.id === s.workspace)!,
    active = s.panes[w.active];
  if (!active) return;
  const tiles = tileGeometry(w.root, s.bounds).panes;
  const rect = (id: string): Rect =>
    s.panes[id].floating ? s.panes[id].rect : tiles[id];
  const a = rect(w.active);
  if (!a) return;
  const horizontal = direction === "left" || direction === "right";
  const sign = direction === "left" || direction === "up" ? -1 : 1;
  return Object.keys(s.panes)
    .filter(
      (id) =>
        id !== w.active &&
        s.panes[id].workspace === w.id &&
        s.panes[id].floating === active.floating,
    )
    .map((id) => {
      const b = rect(id);
      const along = horizontal
        ? b.x + b.width / 2 - a.x - a.width / 2
        : b.y + b.height / 2 - a.y - a.height / 2;
      const across = horizontal
        ? Math.abs(b.y + b.height / 2 - a.y - a.height / 2)
        : Math.abs(b.x + b.width / 2 - a.x - a.width / 2);
      const overlap = horizontal
        ? Math.min(a.y + a.height, b.y + b.height) - Math.max(a.y, b.y)
        : Math.min(a.x + a.width, b.x + b.width) - Math.max(a.x, b.x);
      return {
        id,
        along: along * sign,
        score: Math.abs(along) + across * 2 + (overlap <= 0 ? 10000 : 0),
      };
    })
    .filter((item) => item.along > 1)
    .sort((a, b) => a.score - b.score)[0]?.id;
}

export function swapLeaves(
  tree: Tile | null,
  a: string,
  b: string,
): Tile | null {
  if (!tree) return null;
  if (tree.type === "leaf")
    return { ...tree, id: tree.id === a ? b : tree.id === b ? a : tree.id };
  return {
    ...tree,
    first: swapLeaves(tree.first, a, b)!,
    second: swapLeaves(tree.second, a, b)!,
  };
}

export function resizeTile(
  tree: Tile | null,
  id: string,
  direction: Direction | undefined,
  decrease: boolean,
): Tile | null {
  if (!tree || tree.type === "leaf" || !leaves(tree).includes(id)) return tree;
  const first = leaves(tree.first).includes(id);
  const child = first ? tree.first : tree.second;
  const next = resizeTile(child, id, direction, decrease);
  if (next !== child) return { ...tree, [first ? "first" : "second"]: next };
  const edge =
    tree.axis === "x" ? (first ? "right" : "left") : first ? "down" : "up";
  if (direction && direction !== edge) return tree;
  const ratio = Math.max(
    0.1,
    Math.min(0.9, tree.ratio + (first ? 1 : -1) * (decrease ? -0.04 : 0.04)),
  );
  return ratio === tree.ratio ? tree : { ...tree, ratio };
}
