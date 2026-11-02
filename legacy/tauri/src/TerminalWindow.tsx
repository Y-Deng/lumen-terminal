import {
  useRef,
  type Dispatch,
  type PointerEvent,
  type ReactNode,
} from "react";
import { Maximize2, Minimize2, PanelBottom, X } from "lucide-react";
import {
  gestureRect,
  currentWorkspace,
  paneVisible,
  type Edge,
  type LayoutAction,
  type PaneLayout,
  type Rect,
} from "./pane-layout";

interface Props {
  id: string;
  title: string;
  status: string;
  layout: PaneLayout;
  dispatch: Dispatch<LayoutAction>;
  onClose(): void;
  children: ReactNode;
  tiledRect?: Rect;
}
const edges: Edge[] = ["n", "s", "e", "w", "ne", "nw", "se", "sw"];
export function TerminalWindow({
  id,
  title,
  status,
  layout,
  dispatch,
  onClose,
  children,
  tiledRect,
}: Props) {
  const gesture = useRef<{
    pointer: number;
    x: number;
    y: number;
    rect: Rect;
    edge?: Edge;
  } | null>(null);
  const pane = layout.panes[id];
  if (!pane) return null;
  const w = currentWorkspace(layout);
  const visible = paneVisible(layout, id);
  const maximized = pane.floating ? pane.maximized : w.zoomed === id;
  function start(e: PointerEvent<HTMLElement>, edge?: Edge) {
    if (
      e.button !== 0 ||
      !pane.floating ||
      pane.maximized ||
      (e.target as HTMLElement).closest("button")
    )
      return;
    e.preventDefault();
    e.currentTarget.setPointerCapture(e.pointerId);
    gesture.current = {
      pointer: e.pointerId,
      x: e.clientX,
      y: e.clientY,
      rect: pane.rect,
      edge,
    };
  }
  function move(e: PointerEvent<HTMLElement>) {
    const g = gesture.current;
    if (
      !g ||
      g.pointer !== e.pointerId ||
      !e.currentTarget.hasPointerCapture(e.pointerId)
    )
      return;
    dispatch({
      type: "rect",
      id,
      rect: gestureRect(
        g.rect,
        layout.bounds,
        e.clientX - g.x,
        e.clientY - g.y,
        g.edge,
      ),
    });
  }
  function end(e: PointerEvent<HTMLElement>) {
    gesture.current = null;
    if (e.currentTarget.hasPointerCapture(e.pointerId))
      e.currentTarget.releasePointerCapture(e.pointerId);
  }
  return (
    <section
      className={`terminal-layer ${pane.floating ? "floating-window" : "docked-window tiled-window"} ${w.active === id ? "focused" : ""} ${maximized ? "maximized" : ""}`}
      data-pane-id={id}
      aria-label={`${pane.floating ? "浮动" : "停靠"}终端 ${title}`}
      style={{
        display: visible ? "flex" : "none",
        ...(pane.floating
          ? {
              left: pane.maximized ? 0 : pane.rect.x,
              top: pane.maximized ? 0 : pane.rect.y,
              width: pane.maximized ? "100%" : pane.rect.width,
              height: pane.maximized ? "100%" : pane.rect.height,
              zIndex: 3 + w.order.indexOf(id),
            }
          : maximized
            ? { left: 0, top: 0, width: "100%", height: "100%" }
            : tiledRect
              ? {
                  left: tiledRect.x,
                  top: tiledRect.y,
                  width: tiledRect.width,
                  height: tiledRect.height,
                }
              : {}),
      }}
      onPointerDownCapture={() => {
        if (visible) dispatch({ type: "focus", id });
      }}
      onFocusCapture={() => {
        if (visible && w.active !== id) dispatch({ type: "focus", id });
      }}
    >
      <header
        className="floating-titlebar"
        onPointerDown={start}
        onPointerMove={move}
        onPointerUp={end}
        onPointerCancel={end}
        onLostPointerCapture={() => {
          gesture.current = null;
        }}
        onDoubleClick={(e) => {
          if (!(e.target as HTMLElement).closest("button"))
            dispatch({ type: "maximize", id });
        }}
      >
        <span className={`session-dot ${status}`} />
        <span className="floating-title">{title}</span>
        <span className="floating-caption">
          {pane.floating ? "FLOATING" : "TILED"}
        </span>
        <button
          className="icon-button"
          title="浮动 / 平铺窗口 · Ctrl Alt F"
          aria-label={pane.floating ? "停靠窗口" : "浮动窗口"}
          onClick={() => dispatch({ type: "toggle", id })}
        >
          <PanelBottom size={13} />
        </button>
        <button
          className="icon-button"
          title={maximized ? "还原窗口" : "最大化窗口"}
          aria-label={maximized ? "还原窗口" : "最大化窗口"}
          onClick={() => dispatch({ type: "maximize", id })}
        >
          {maximized ? <Minimize2 size={13} /> : <Maximize2 size={13} />}
        </button>
        <button
          className="icon-button"
          title="关闭窗口"
          aria-label="关闭窗口"
          onClick={onClose}
        >
          <X size={14} />
        </button>
      </header>
      <div className="terminal-window-content">{children}</div>
      {pane.floating &&
        !pane.maximized &&
        edges.map((edge) => (
          <div
            key={edge}
            className={`window-resize resize-${edge}`}
            data-edge={edge}
            onPointerDown={(e) => start(e, edge)}
            onPointerMove={move}
            onPointerUp={end}
            onPointerCancel={end}
            onLostPointerCapture={() => {
              gesture.current = null;
            }}
          />
        ))}
    </section>
  );
}
