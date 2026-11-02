// Window-management subset of Zellij's default preset (v0.43.1).
// Unsupported session/plugin actions are deliberately not advertised.
export type Mode = "normal" | "locked" | "pane" | "tab" | "resize" | "move";
export type Direction = "left" | "right" | "up" | "down";
export type WindowCommand =
  | { type: "new"; axis?: "x" | "y" }
  | { type: "focus"; direction: Direction; orTab?: boolean }
  | { type: "resize"; direction?: Direction; decrease: boolean }
  | { type: "move"; direction?: Direction; backwards?: boolean }
  | { type: "tab-cycle" | "tab-reorder"; backwards: boolean }
  | { type: "tab-select"; index: number }
  | {
      type:
        | "close"
        | "maximize"
        | "floats"
        | "embed"
        | "frames"
        | "cycle"
        | "tab-new"
        | "tab-close"
        | "tab-rename"
        | "tab-last";
    };
interface Key {
  key: string;
  ctrlKey: boolean;
  altKey: boolean;
  shiftKey: boolean;
  metaKey: boolean;
  isComposing?: boolean;
  getModifierState?(key: string): boolean;
}
const directions: Record<string, Direction> = {
  h: "left",
  ArrowLeft: "left",
  l: "right",
  ArrowRight: "right",
  k: "up",
  ArrowUp: "up",
  j: "down",
  ArrowDown: "down",
};
export const modeHints: Record<Mode, string> = {
  normal:
    "Ctrl P 窗格 · Ctrl T 标签 · Ctrl N 缩放 · Ctrl H 移动 · Alt F 浮窗 · Ctrl G 透传",
  locked: "按键透传至终端 / Neovim · Ctrl G 返回窗口控制",
  pane: "r 右分屏 · d 下分屏 · n 新窗格 · hjkl 焦点 · f 最大化 · w 浮窗 · e 浮动/平铺 · x 关闭 · z 标题 · Esc 返回",
  tab: "n 新标签 · h/l 切换 · 1–8 直达 · Tab 上次 · r 重命名 · x 关闭 · Esc 返回",
  resize:
    "hjkl / 方向键 向该边扩大 · Shift hjkl 缩小 · +/- 整体缩放 · Esc 返回",
  move: "hjkl / 方向键 移动 · n/Tab 下一位置 · p 上一位置 · Esc 返回",
};
export function windowKey(
  mode: Mode,
  e: Key,
): { mode: Mode; command?: WindowCommand } | null {
  if (e.isComposing || e.getModifierState?.("AltGraph") || e.metaKey)
    return null;
  const ctrl = e.ctrlKey && !e.altKey && !e.shiftKey;
  if (ctrl && e.key.toLowerCase() === "g")
    return { mode: mode === "locked" ? "normal" : "locked" };
  if (mode === "locked") return null;
  if (ctrl) {
    const prefix: Record<string, Mode> = {
      p: "pane",
      t: "tab",
      n: "resize",
      h: "move",
    };
    const next = prefix[e.key.toLowerCase()];
    if (next) return { mode: mode === next ? "normal" : next };
  }
  const key = e.key,
    direction = directions[key.length === 1 ? key.toLowerCase() : key];
  const stay = (command: WindowCommand) => ({ mode, command });
  const done = (command: WindowCommand) => ({
    mode: "normal" as Mode,
    command,
  });
  if (e.altKey && !e.ctrlKey) {
    if (!e.shiftKey && direction)
      return stay({
        type: "focus",
        direction,
        orTab: direction === "left" || direction === "right",
      });
    if (key === "n") return stay({ type: "new" });
    if (key === "f") return stay({ type: "floats" });
    if (key === "i" || key === "o")
      return stay({ type: "tab-reorder", backwards: key === "i" });
    if (["=", "+", "-"].includes(key))
      return stay({ type: "resize", decrease: key === "-" });
  }
  if (mode === "normal") return null;
  if (!e.altKey && !e.ctrlKey) {
    if (key === "Escape" || key === "Enter") return { mode: "normal" };
    if (mode === "pane") {
      if (!e.shiftKey && direction) return stay({ type: "focus", direction });
      if (key === "n" || key === "r" || key === "d")
        return done({
          type: "new",
          axis: key === "r" ? "x" : key === "d" ? "y" : undefined,
        });
      const actions = {
        p: "cycle",
        x: "close",
        f: "maximize",
        w: "floats",
        e: "embed",
        z: "frames",
      } as const;
      const type = actions[key as keyof typeof actions];
      if (type) return key === "p" ? stay({ type }) : done({ type });
    }
    if (mode === "tab") {
      if (direction)
        return stay({
          type: "tab-cycle",
          backwards: direction === "left" || direction === "up",
        });
      if (/^[1-9]$/.test(key))
        return done({ type: "tab-select", index: Number(key) - 1 });
      const actions = {
        n: "tab-new",
        x: "tab-close",
        r: "tab-rename",
        Tab: "tab-last",
      } as const;
      const type = actions[key as keyof typeof actions];
      if (type) return key === "Tab" ? stay({ type }) : done({ type });
    }
    if (mode === "resize") {
      if (direction)
        return stay({ type: "resize", direction, decrease: e.shiftKey });
      if (["=", "+", "-"].includes(key))
        return stay({ type: "resize", decrease: key === "-" });
    }
    if (mode === "move") {
      if (direction) return stay({ type: "move", direction });
      if (["n", "Tab", "p"].includes(key))
        return stay({ type: "move", backwards: key === "p" });
    }
  }
  // Modal keys must never leak commands into a running Shell or editor.
  return { mode };
}
