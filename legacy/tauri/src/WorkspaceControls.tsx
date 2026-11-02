import { useState, useEffect, useRef, type Dispatch } from "react";
import { Plus, X, Save, RotateCcw, Trash2 } from "lucide-react";
import {
  currentWorkspace,
  MAX_WORKSPACES,
  type LayoutAction,
  type PaneLayout,
} from "./pane-layout";
import type { Divider } from "./split-tree";
export function WorkspaceTabs({
  layout,
  dispatch,
  onClose,
  onSave,
  onRestore,
  onForget,
  renameToken,
  onRenameEnd,
}: {
  layout: PaneLayout;
  dispatch: Dispatch<LayoutAction>;
  onClose(id: string): void;
  onSave(): void;
  onRestore(): void;
  onForget(): void;
  renameToken: number;
  onRenameEnd(): void;
}) {
  const [rename, setRename] = useState<{ id: string; text: string } | null>(
    null,
  );
  const w = currentWorkspace(layout);
  const finishing = useRef(false);
  useEffect(() => {
    if (renameToken) setRename({ id: w.id, text: w.name });
    // Only a new request opens the editor, not subsequent layout updates.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [renameToken]);
  function finish(commit = true) {
    // Returning focus to xterm fires blur synchronously before React removes
    // the input. Never let that second event commit a cancelled edit.
    if (finishing.current) return;
    finishing.current = true;
    if (commit && rename)
      dispatch({ type: "workspace-rename", id: rename.id, name: rename.text });
    setRename(null);
    onRenameEnd();
  }
  return (
    <div className="workspace-tabs">
      <div
        className="workspace-tab-list"
        role="tablist"
        aria-label="工作区标签页"
        onKeyDown={(e) => {
          if ((e.target as HTMLElement).getAttribute("role") !== "tab") return;
          const direction =
            e.key === "ArrowLeft" ? -1 : e.key === "ArrowRight" ? 1 : 0;
          if (!direction) return;
          e.preventDefault();
          const target =
            layout.workspaces[
              (layout.workspaces.findIndex((item) => item.id === w.id) +
                direction +
                layout.workspaces.length) %
                layout.workspaces.length
            ];
          dispatch({ type: "workspace-select", id: target.id });
        }}
      >
        {layout.workspaces.map((item) => (
          <div
            className={`workspace-tab ${item.id === w.id ? "selected" : ""}`}
            key={item.id}
          >
            {rename?.id === item.id ? (
              <input
                autoFocus
                aria-label="工作区名称"
                maxLength={40}
                value={rename.text}
                onChange={(e) => setRename({ ...rename, text: e.target.value })}
                onFocus={() => {
                  finishing.current = false;
                }}
                onBlur={() => finish()}
                onKeyDown={(e) => {
                  if (e.key === "Enter") {
                    e.preventDefault();
                    finish();
                  }
                  if (e.key === "Escape") {
                    e.preventDefault();
                    finish(false);
                  }
                }}
              />
            ) : (
              <button
                role="tab"
                aria-selected={item.id === w.id}
                title="双击重命名工作区"
                onDoubleClick={() =>
                  setRename({ id: item.id, text: item.name })
                }
                onClick={() =>
                  dispatch({ type: "workspace-select", id: item.id })
                }
              >
                {item.name}
              </button>
            )}
            <button
              className="icon-button"
              aria-label={`关闭工作区 ${item.name}`}
              onClick={() => onClose(item.id)}
            >
              <X size={12} />
            </button>
          </div>
        ))}
      </div>
      <button
        className="icon-button"
        aria-label="新建工作区"
        title="新建工作区 · Ctrl Alt T"
        disabled={layout.workspaces.length >= MAX_WORKSPACES}
        onClick={() =>
          dispatch({ type: "workspace-add", id: crypto.randomUUID() })
        }
      >
        <Plus size={14} />
      </button>
      <button
        className="icon-button"
        aria-label="重命名工作区"
        title="重命名工作区"
        onClick={() => setRename({ id: w.id, text: w.name })}
      >
        <span>✎</span>
      </button>
      <button
        className="icon-button"
        aria-label="保存布局"
        title="保存布局 · 下次启动恢复窗格，不恢复进程或命令"
        onClick={onSave}
      >
        <Save size={14} />
      </button>
      <button
        className="icon-button"
        aria-label="恢复布局"
        title="恢复上次保存的布局；复用现有会话，保留多余会话"
        onClick={onRestore}
      >
        <RotateCcw size={14} />
      </button>
      <button
        className="icon-button"
        aria-label="清除已保存布局"
        title="只清除保存记录，不关闭当前会话"
        onClick={onForget}
      >
        <Trash2 size={13} />
      </button>
    </div>
  );
}
export function SplitDivider({
  divider: d,
  dispatch,
}: {
  divider: Divider;
  dispatch: Dispatch<LayoutAction>;
}) {
  return (
    <div
      className={`tile-divider axis-${d.axis}`}
      style={{
        left: d.rect.x,
        top: d.rect.y,
        width: d.rect.width,
        height: d.rect.height,
      }}
      role="separator"
      aria-label={d.axis === "x" ? "调整左右分屏" : "调整上下分屏"}
      aria-orientation={d.axis === "x" ? "vertical" : "horizontal"}
      aria-valuenow={Math.round(d.ratio * 100)}
      aria-valuemin={10}
      aria-valuemax={90}
      tabIndex={0}
      data-split-id={d.id}
      onKeyDown={(e) => {
        const delta = ["ArrowLeft", "ArrowUp"].includes(e.key)
          ? -0.025
          : ["ArrowRight", "ArrowDown"].includes(e.key)
            ? 0.025
            : 0;
        if (delta) {
          e.preventDefault();
          dispatch({ type: "ratio", id: d.id, ratio: d.ratio + delta });
        }
      }}
      onPointerDown={(e) => {
        if (e.button === 0) {
          e.currentTarget.setPointerCapture(e.pointerId);
          e.currentTarget.focus();
          e.preventDefault();
        }
      }}
      onPointerMove={(e) => {
        if (!e.currentTarget.hasPointerCapture(e.pointerId)) return;
        const bounds = e.currentTarget.parentElement!.getBoundingClientRect();
        dispatch({
          type: "ratio",
          id: d.id,
          ratio:
            d.axis === "x"
              ? (e.clientX - bounds.left - d.parent.x) / d.parent.width
              : (e.clientY - bounds.top - d.parent.y) / d.parent.height,
        });
      }}
      onPointerUp={(e) => {
        if (e.currentTarget.hasPointerCapture(e.pointerId))
          e.currentTarget.releasePointerCapture(e.pointerId);
      }}
      onPointerCancel={(e) => {
        if (e.currentTarget.hasPointerCapture(e.pointerId))
          e.currentTarget.releasePointerCapture(e.pointerId);
      }}
    />
  );
}
