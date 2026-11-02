import type { Bounds, Rect } from "./pane-layout";
export type Axis = "x" | "y";
export type Tile =
  | { type: "leaf"; id: string }
  | {
      type: "split";
      id: string;
      axis: Axis;
      ratio: number;
      first: Tile;
      second: Tile;
    };
export interface DockAnchor {
  target: string;
  neighbors?: string[];
  axis: Axis;
  before: boolean;
  ratio: number;
}
export interface Divider {
  id: string;
  axis: Axis;
  ratio: number;
  rect: Rect;
  parent: Rect;
}
export const leaves = (tree: Tile | null): string[] =>
  !tree
    ? []
    : tree.type === "leaf"
      ? [tree.id]
      : [...leaves(tree.first), ...leaves(tree.second)];
export function removeLeaf(tree: Tile | null, id: string): Tile | null {
  if (!tree || tree.type === "leaf") return tree?.id === id ? null : tree;
  const first = removeLeaf(tree.first, id),
    second = removeLeaf(tree.second, id);
  return !first ? second : !second ? first : { ...tree, first, second };
}
export function insertLeaf(
  tree: Tile | null,
  id: string,
  target: string,
  axis: Axis = "x",
  before = false,
  ratio = 0.5,
  neighbors?: string[],
): Tile {
  const leaf: Tile = { type: "leaf", id };
  if (!tree) return leaf;
  if (!leaves(tree).includes(target)) target = leaves(tree).at(-1)!;
  const ids = new Set<string>();
  function collect(node: Tile) {
    if (node.type === "split") {
      ids.add(node.id);
      collect(node.first);
      collect(node.second);
    }
  }
  collect(tree);
  let splitId = `split-${id}`,
    suffix = 0;
  while (ids.has(splitId)) splitId = `split-${id}-${++suffix}`;
  const matchesGroup = (node: Tile) =>
    !!neighbors?.length &&
    leaves(node).length === neighbors.length &&
    leaves(node).every((key) => neighbors.includes(key));
  function hasGroup(node: Tile): boolean {
    return (
      matchesGroup(node) ||
      (node.type === "split" && (hasGroup(node.first) || hasGroup(node.second)))
    );
  }
  const restoreGroup = hasGroup(tree);
  function insert(node: Tile): Tile {
    if (
      restoreGroup
        ? matchesGroup(node)
        : node.type === "leaf" && node.id === target
    )
      return {
        type: "split",
        id: splitId,
        axis,
        ratio,
        first: before ? leaf : node,
        second: before ? node : leaf,
      };
    if (node.type === "leaf") return node;
    return { ...node, first: insert(node.first), second: insert(node.second) };
  }
  return insert(tree);
}
export function dockAnchor(
  tree: Tile | null,
  id: string,
): DockAnchor | undefined {
  if (!tree || tree.type === "leaf") return;
  if (tree.first.type === "leaf" && tree.first.id === id)
    return {
      target: leaves(tree.second)[0],
      neighbors: leaves(tree.second),
      axis: tree.axis,
      ratio: tree.ratio,
      before: true,
    };
  if (tree.second.type === "leaf" && tree.second.id === id)
    return {
      target: leaves(tree.first).at(-1)!,
      neighbors: leaves(tree.first),
      axis: tree.axis,
      ratio: tree.ratio,
      before: false,
    };
  return dockAnchor(tree.first, id) ?? dockAnchor(tree.second, id);
}
export function changeRatio(
  tree: Tile | null,
  id: string,
  ratio: number,
): Tile | null {
  if (!tree || tree.type === "leaf") return tree;
  return tree.id === id
    ? { ...tree, ratio: Math.min(0.9, Math.max(0.1, ratio)) }
    : {
        ...tree,
        first: changeRatio(tree.first, id, ratio)!,
        second: changeRatio(tree.second, id, ratio)!,
      };
}
function minimum(tree: Tile): Bounds {
  if (tree.type === "leaf") return { width: 180, height: 120 };
  const a = minimum(tree.first),
    b = minimum(tree.second);
  return tree.axis === "x"
    ? { width: a.width + b.width + 6, height: Math.max(a.height, b.height) }
    : { width: Math.max(a.width, b.width), height: a.height + b.height + 6 };
}
export function tileGeometry(
  tree: Tile | null,
  bounds: Bounds,
): { panes: Record<string, Rect>; dividers: Divider[] } {
  const panes: Record<string, Rect> = {},
    dividers: Divider[] = [];
  function visit(node: Tile, rect: Rect) {
    if (node.type === "leaf") {
      panes[node.id] = rect;
      return;
    }
    const x = node.axis === "x",
      extent = x ? rect.width : rect.height,
      gap = Math.min(6, extent),
      usable = extent - gap;
    const a = minimum(node.first),
      b = minimum(node.second),
      ma = x ? a.width : a.height,
      mb = x ? b.width : b.height;
    // In very small windows minimums scale together; never create negative or offscreen panes.
    const scale = Math.min(1, usable / (ma + mb));
    const cut = Math.min(
      usable - mb * scale,
      Math.max(ma * scale, usable * node.ratio),
    );
    const first = { ...rect, ...(x ? { width: cut } : { height: cut }) };
    const divider = {
      ...rect,
      ...(x
        ? { x: rect.x + cut, width: gap }
        : { y: rect.y + cut, height: gap }),
    };
    const second = {
      ...rect,
      ...(x
        ? { x: rect.x + cut + gap, width: usable - cut }
        : { y: rect.y + cut + gap, height: usable - cut }),
    };
    dividers.push({
      id: node.id,
      axis: node.axis,
      ratio: node.ratio,
      rect: divider,
      parent: rect,
    });
    visit(node.first, first);
    visit(node.second, second);
  }
  if (tree) visit(tree, { x: 0, y: 0, ...bounds });
  return { panes, dividers };
}
