import {
  useCallback,
  useEffect,
  useMemo,
  useReducer,
  useRef,
  useState,
} from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import {
  Terminal as TerminalIcon,
  Plus,
  FolderOpen,
  ChevronDown,
  X,
  PanelRight,
  Search,
  Braces,
  Image,
  ArrowUpRight,
  Command,
  CircleHelp,
  Check,
  FileText,
  Copy,
  Minus,
  Maximize2,
  PanelsTopLeft,
  Eye,
  EyeOff,
  Columns2,
  Rows2,
} from "lucide-react";
import { TerminalPane, type TerminalHandle } from "./TerminalPane";
import { TerminalWindow } from "./TerminalWindow";
import {
  currentWorkspace,
  initialLayout,
  paneLayout,
  paneVisible,
  type PaneLayout,
} from "./pane-layout";
import { tileGeometry, type Axis } from "./split-tree";
import {
  decodeLayout,
  encodeLayout,
  LAYOUT_STORAGE_KEY,
  mergeLayout,
} from "./layout-storage";
import { SplitDivider, WorkspaceTabs } from "./WorkspaceControls";
import {
  windowKey,
  modeHints,
  type Mode,
  type WindowCommand,
} from "./window-keys";
import { PreviewPane } from "./PreviewPane";
import {
  classify,
  formula,
  isText,
  welcome,
  type PreviewDoc,
  type Profile,
  type SessionStatus,
} from "./model";

const desktop = isTauri();
const fallbackProfiles: Profile[] = [
  { id: "powershell", name: "PowerShell", description: "Windows · 本地终端" },
  { id: "wsl", name: "WSL", description: "Linux · 默认发行版" },
  { id: "cmd", name: "Command Prompt", description: "Windows · 命令提示符" },
];
interface Session {
  key: string;
  profile: Profile;
  status: SessionStatus;
  detail?: string;
}
const statusName = {
  starting: "正在连接",
  running: "运行中",
  exited: "已结束",
  error: "连接错误",
};

export function App() {
  const [compact, setCompact] = useState(() => {
    try {
      return localStorage.getItem("lumen.compact-ui.v1") !== "false";
    } catch {
      return true;
    }
  });
  const [frames, setFrames] = useState(false),
    [keyMode, setKeyMode] = useState<Mode>("normal"),
    [renameToken, setRenameToken] = useState(0);
  const lastWorkspace = useRef(""),
    previousWorkspace = useRef("main");
  useEffect(() => {
    try {
      localStorage.setItem("lumen.compact-ui.v1", String(compact));
    } catch {
      /* UI still works without storage. */
    }
  }, [compact]);
  const [profiles, setProfiles] = useState(fallbackProfiles),
    [sessions, setSessions] = useState<Session[]>([]);
  const [layout, dispatchLayout] = useReducer(paneLayout, initialLayout);
  const currentWorkspaceLayout = currentWorkspace(layout);
  const active = currentWorkspaceLayout.active;
  useEffect(() => {
    if (previousWorkspace.current !== layout.workspace) {
      lastWorkspace.current = previousWorkspace.current;
      previousWorkspace.current = layout.workspace;
    }
  }, [layout.workspace]);
  const geometry = useMemo(
    () => tileGeometry(currentWorkspaceLayout.root, layout.bounds),
    [currentWorkspaceLayout.root, layout.bounds],
  );
  const [doc, setDoc] = useState<PreviewDoc>(welcome),
    [preview, setPreview] = useState(!desktop && !compact),
    [expanded, setExpanded] = useState(false);
  const [split, setSplit] = useState(48),
    [fontSize, setFontSize] = useState(14),
    [menu, setMenu] = useState(false),
    [help, setHelp] = useState(false);
  const [palette, setPalette] = useState(false),
    [searching, setSearching] = useState(false),
    [query, setQuery] = useState(""),
    [notice, setNotice] = useState("");
  const [closing, setClosing] = useState<string | null>(null),
    [loading, setLoading] = useState(false);
  const [closingWorkspace, setClosingWorkspace] = useState<string | null>(null);
  const handles = useRef(new Map<string, TerminalHandle>()),
    fileInput = useRef<HTMLInputElement>(null),
    workspace = useRef<HTMLDivElement>(null),
    terminalStack = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (help || palette) {
      setKeyMode("normal");
      document
        .querySelector<HTMLButtonElement>('[role="dialog"] button')
        ?.focus();
    }
  }, [help, palette]);
  const docRef = useRef(doc);
  docRef.current = doc;
  const opening = useRef(false);
  const sessionKeys = useRef(new Set<string>());
  const showNotice = useCallback((text: string) => setNotice(text), []);
  useEffect(() => {
    if (!notice) return;
    const timer = setTimeout(() => setNotice(""), 5500);
    return () => clearTimeout(timer);
  }, [notice]);
  const addSession = useCallback(
    (profile: Profile, floating = false, axis: Axis = "x") => {
      setMenu(false);
      setExpanded(false);
      if (!desktop) {
        showNotice(
          "浏览器模式可体验窗口布局，但不运行 Shell；真实终端请使用桌面客户端。",
        );
      }
      if (sessionKeys.current.size >= 8) {
        showNotice("最多同时打开 8 个终端，请先关闭一个会话。");
        return;
      }
      const key = crypto.randomUUID();
      sessionKeys.current.add(key);
      setSessions((items) => [...items, { key, profile, status: "starting" }]);
      dispatchLayout({
        type: "add",
        id: key,
        floating,
        axis,
        profile: profile.id,
      });
    },
    [showNotice],
  );
  const applySaved = useCallback(
    (saved: PaneLayout, available: Profile[], live: PaneLayout) => {
      const next = mergeLayout(saved, live);
      const additions = Object.entries(next.panes)
        .filter(([key]) => !sessionKeys.current.has(key))
        .map(([key, pane]) => {
          const profile = available.find((item) => item.id === pane.profile);
          if (!profile) throw new Error(`当前没有 ${pane.profile} 配置`);
          return { key, profile, status: "starting" as const };
        });
      additions.forEach((item) => sessionKeys.current.add(item.key));
      setSessions((items) => [...items, ...additions]);
      dispatchLayout({ type: "restore", layout: next });
      setExpanded(false);
    },
    [],
  );
  function saveLayout() {
    try {
      localStorage.setItem(LAYOUT_STORAGE_KEY, encodeLayout(layout));
      showNotice(
        "布局已保存在本机，下次启动恢复窗格并新建进程；不会保存或重放命令。",
      );
    } catch (error) {
      showNotice(`无法保存布局：${String(error)}`);
    }
  }
  function restoreLayout() {
    try {
      const source = localStorage.getItem(LAYOUT_STORAGE_KEY);
      if (!source) {
        showNotice("还没有保存的布局。");
        return;
      }
      const saved = decodeLayout(
        source,
        profiles.map((item) => item.id),
      );
      applySaved(saved, profiles, layout);
      showNotice(
        "已恢复布局；现有进程不中断，多余会话保留为浮窗，缺失会话重新启动。",
      );
    } catch (error) {
      showNotice(String(error));
    }
  }
  useEffect(() => {
    const stack = terminalStack.current;
    if (!stack) return;
    const observer = new ResizeObserver(() =>
      dispatchLayout({
        type: "bounds",
        bounds: { width: stack.clientWidth, height: stack.clientHeight },
      }),
    );
    observer.observe(stack);
    return () => observer.disconnect();
  }, []);
  useEffect(() => {
    let disposed = false;
    void (
      desktop
        ? invoke<Profile[]>("profiles")
        : Promise.resolve(fallbackProfiles)
    )
      .then((items) => {
        if (!disposed) {
          setProfiles(items);
          try {
            const source = localStorage.getItem(LAYOUT_STORAGE_KEY);
            if (source) {
              applySaved(
                decodeLayout(
                  source,
                  items.map((item) => item.id),
                ),
                items,
                initialLayout,
              );
              showNotice(
                "已恢复保存的工作区布局。这里是新进程，之前的命令与编辑状态不会恢复。",
              );
              return;
            }
          } catch (error) {
            showNotice(`启动布局未恢复：${String(error)}`);
          }
          if (desktop && items[0]) addSession(items[0]);
        }
      })
      .catch((error) => showNotice(String(error)));
    return () => {
      disposed = true;
    };
  }, [addSession, showNotice, applySaved]);
  const changeDoc = useCallback((next: PreviewDoc) => {
    const old = docRef.current;
    if (old.native && old.id !== next.id)
      void invoke("release_preview", { id: old.id }).catch(() => {});
    setDoc(next);
    setPreview(true);
  }, []);
  const openFile = useCallback(async () => {
    if (opening.current) return;
    if (!desktop) {
      fileInput.current?.click();
      return;
    }
    opening.current = true;
    setLoading(true);
    try {
      const next = await invoke<PreviewDoc | null>("pick_preview");
      if (next) changeDoc({ ...next, native: true });
    } catch (error) {
      showNotice(String(error));
    } finally {
      opening.current = false;
      setLoading(false);
    }
  }, [changeDoc, showNotice]);
  async function readBrowserFile(file: File) {
    try {
      const [kind, mime] = classify(file.name, file.size);
      let content: string;
      if (isText(kind))
        content = new TextDecoder("utf-8", { fatal: true })
          .decode(await file.arrayBuffer())
          .replace(/^\uFEFF/, "");
      else
        content = await new Promise<string>((resolve, reject) => {
          const reader = new FileReader();
          reader.onload = () => resolve(String(reader.result).split(",")[1]);
          reader.onerror = reject;
          reader.readAsDataURL(file);
        });
      changeDoc({
        id: crypto.randomUUID(),
        name: file.name,
        path: file.name,
        kind,
        mime,
        content,
        version: "",
        size: file.size,
      });
    } catch (error) {
      showNotice(String(error));
    }
  }
  useEffect(() => {
    if (!doc.native || !isText(doc.kind)) return;
    let disposed = false,
      timer: ReturnType<typeof setTimeout>;
    async function refresh() {
      try {
        const next = await invoke<PreviewDoc | null>("refresh_preview", {
          id: doc.id,
          version: docRef.current.version,
        });
        if (!disposed && next) setDoc({ ...next, native: true });
        if (!disposed) timer = setTimeout(refresh, 2000);
      } catch (error) {
        if (!disposed) showNotice(`实时预览已暂停：${String(error)}`);
      }
    }
    timer = setTimeout(refresh, 2000);
    return () => {
      disposed = true;
      clearTimeout(timer);
    };
  }, [doc.id, doc.native, doc.kind, showNotice]);
  function previewSelection() {
    const text = handles.current.get(active)?.selection();
    if (!text?.trim()) {
      showNotice("请先在终端里用鼠标选中 Markdown 或公式文本。");
      return;
    }
    changeDoc({
      ...welcome,
      id: crypto.randomUUID(),
      name: "selection.md",
      path: "终端 / 选中文本",
      content: text,
    });
  }
  function closeSession(key: string) {
    sessionKeys.current.delete(key);
    setSessions((items) => items.filter((item) => item.key !== key));
    dispatchLayout({ type: "remove", id: key });
    setClosing((value) => (value === key ? null : value));
  }
  function closeWorkspace(id: string) {
    const keys = new Set(
      Object.entries(layout.panes)
        .filter(([, pane]) => pane.workspace === id)
        .map(([key]) => key),
    );
    keys.forEach((key) => sessionKeys.current.delete(key));
    setSessions((items) => items.filter((item) => !keys.has(item.key)));
    dispatchLayout({ type: "workspace-close", id });
    setClosingWorkspace(null);
  }
  useEffect(() => {
    function command(action: WindowCommand) {
      switch (action.type) {
        case "new": {
          const rect = geometry.panes[active];
          addSession(
            profiles[0],
            !action.axis &&
              currentWorkspaceLayout.shown &&
              currentWorkspaceLayout.order.length > 0,
            action.axis ?? (rect && rect.width < rect.height * 1.8 ? "y" : "x"),
          );
          break;
        }
        case "focus":
          dispatchLayout({
            type: "direction",
            direction: action.direction,
            orTab: action.orTab,
          });
          break;
        case "resize":
          dispatchLayout({
            type: "resize-active",
            direction: action.direction,
            decrease: action.decrease,
          });
          break;
        case "move":
          dispatchLayout({
            type: "move-active",
            direction: action.direction,
            backwards: action.backwards,
          });
          break;
        case "cycle":
          dispatchLayout({ type: "cycle", backwards: false });
          break;
        case "close":
          if (active) setClosing(active);
          break;
        case "maximize":
          if (active) dispatchLayout({ type: "maximize", id: active });
          break;
        case "embed":
          if (active) dispatchLayout({ type: "toggle", id: active });
          break;
        case "frames":
          setFrames((value) => !value);
          break;
        case "floats":
          if (!currentWorkspaceLayout.order.length)
            addSession(profiles[0], true);
          else dispatchLayout({ type: "visibility" });
          break;
        case "tab-new":
          if (layout.workspaces.length >= 8 || sessionKeys.current.size >= 8) {
            showNotice("最多 8 个工作区、8 个终端，请先关闭一个。");
            break;
          }
          dispatchLayout({ type: "workspace-add", id: crypto.randomUUID() });
          addSession(profiles[0]);
          break;
        case "tab-close":
          setClosingWorkspace(layout.workspace);
          break;
        case "tab-rename":
          setRenameToken((value) => value + 1);
          break;
        case "tab-cycle":
          dispatchLayout({
            type: "workspace-cycle",
            backwards: action.backwards,
          });
          break;
        case "tab-reorder":
          dispatchLayout({
            type: "workspace-reorder",
            backwards: action.backwards,
          });
          break;
        case "tab-select": {
          const tab = layout.workspaces[action.index];
          if (tab) dispatchLayout({ type: "workspace-select", id: tab.id });
          break;
        }
        case "tab-last":
          dispatchLayout({
            type: "workspace-select",
            id: lastWorkspace.current,
          });
          break;
      }
      setExpanded(false);
    }
    function keydown(e: KeyboardEvent) {
      if (e.isComposing || e.getModifierState("AltGraph")) return;
      const consume = () => {
        e.preventDefault();
        e.stopImmediatePropagation();
        handles.current.get(active)?.releaseShortcut();
      };
      if (help || palette || closing || closingWorkspace || searching || menu) {
        if (e.key === "Escape") {
          consume();
          setHelp(false);
          setPalette(false);
          setMenu(false);
          setSearching(false);
          setClosing(null);
          setClosingWorkspace(null);
          handles.current.get(active)?.focus();
        }
        if (
          e.key === "Tab" &&
          (help || palette || closing || closingWorkspace)
        ) {
          const buttons = Array.from(
            document.querySelectorAll<HTMLElement>(
              '[role="dialog"] button:not(:disabled), [role="dialog"] input',
            ),
          );
          const index = buttons.indexOf(document.activeElement as HTMLElement);
          if (
            buttons.length &&
            (index < 0 ||
              (e.shiftKey ? index === 0 : index === buttons.length - 1))
          ) {
            consume();
            buttons[e.shiftKey ? buttons.length - 1 : 0].focus();
          }
        }
        // Native dialog buttons keep Enter/Tab semantics, never forward into PTY.
        return;
      }
      const target = e.target as HTMLElement | null;
      if (
        target?.closest("input, select, textarea, [contenteditable=true]") &&
        !target.classList.contains("xterm-helper-textarea")
      )
        return;
      const key = e.key.toLowerCase();
      if (
        keyMode !== "locked" &&
        e.ctrlKey &&
        e.shiftKey &&
        !e.altKey &&
        !e.metaKey &&
        ["h", "s", "?", "/"].includes(key)
      ) {
        consume();
        if (e.repeat) return;
        if (key === "h") {
          setCompact((value) => !value);
          handles.current.get(active)?.focus();
        } else if (key === "s") saveLayout();
        else setHelp(true);
        return;
      }
      const result = windowKey(keyMode, e);
      if (result) {
        consume();
        if (
          e.repeat &&
          (!result.command ||
            !["focus", "resize", "move"].includes(result.command.type))
        )
          return;
        setKeyMode(result.mode);
        if (result.command) command(result.command);
        return;
      }
      if (keyMode === "locked") return;
      if (
        !(e.ctrlKey || e.metaKey) ||
        e.isComposing ||
        e.getModifierState("AltGraph")
      )
        return;
      const layoutKey =
        e.altKey &&
        ["n", "f", "h", "t", "v", "s", "arrowright", "arrowleft"].includes(key);
      const appKey =
        key === "o" || (e.shiftKey && ["t", "p", "b", "f"].includes(key));
      if (!layoutKey && !appKey) return;
      // Capture before xterm so app shortcuts never become Shell/TUI input.
      e.preventDefault();
      e.stopImmediatePropagation();
      handles.current.get(active)?.releaseShortcut();
      if (layoutKey) {
        if (help || palette || closing || closingWorkspace) return;
        if (key === "n") addSession(profiles[0], true);
        if (key === "f" && active)
          dispatchLayout({ type: "toggle", id: active });
        if (key === "h") dispatchLayout({ type: "visibility" });
        if (key === "t")
          dispatchLayout({ type: "workspace-add", id: crypto.randomUUID() });
        if (key === "v" || key === "s")
          addSession(
            sessions.find((item) => item.key === active)?.profile ??
              profiles[0],
            false,
            key === "v" ? "x" : "y",
          );
        if (key.startsWith("arrow"))
          dispatchLayout({ type: "cycle", backwards: key === "arrowleft" });
        setExpanded(false);
        return;
      }
      if (e.key.toLowerCase() === "o") {
        e.preventDefault();
        void openFile();
      }
      if (e.shiftKey && e.key.toLowerCase() === "t") {
        e.preventDefault();
        if (sessions.length < 8) addSession(profiles[0]);
      }
      if (e.shiftKey && e.key.toLowerCase() === "p") {
        e.preventDefault();
        setPalette((value) => !value);
      }
      if (e.shiftKey && e.key.toLowerCase() === "b") {
        e.preventDefault();
        setPreview((value) => !value);
        setExpanded(false);
      }
      if (e.shiftKey && e.key.toLowerCase() === "f") {
        e.preventDefault();
        setSearching((value) => !value);
      }
    }
    window.addEventListener("keydown", keydown, true);
    return () => window.removeEventListener("keydown", keydown, true);
  }, [
    profiles,
    addSession,
    openFile,
    sessions.length,
    active,
    help,
    palette,
    closing,
    closingWorkspace,
    sessions,
    layout,
    geometry,
    currentWorkspaceLayout,
    keyMode,
    searching,
    menu,
  ]);
  const current = sessions.find((item) => item.key === active);
  return (
    <div
      className={`app-shell ${compact ? "compact-ui" : "full-ui"} ${frames ? "show-pane-frames" : ""}`}
      data-key-mode={keyMode}
    >
      <aside className="sidebar">
        <a
          className="brand"
          href="#"
          onClick={(e) => {
            e.preventDefault();
            changeDoc(welcome);
          }}
          aria-label="Lumen 首页"
        >
          <span className="brand-mark">✳</span>
          <span>
            lumen<span className="brand-period">.</span>
          </span>
        </a>
        <div className="workspace-label">
          <span className="workspace-avatar">L</span>
          <div>
            个人工作台<small>LOCAL WORKSPACE</small>
          </div>
          <span className="online-dot" />
        </div>
        <button className="command-trigger" onClick={() => setPalette(true)}>
          <Search size={14} />
          <span>快捷操作</span>
          <kbd>⌃ ⇧ P</kbd>
        </button>
        <div className="section-label">
          终端会话 <span>{String(sessions.length).padStart(2, "0")}</span>
        </div>
        <div className="session-list">
          {sessions.map((session, index) => (
            <div
              className={`session-item ${active === session.key ? "active" : ""}`}
              key={session.key}
            >
              <button
                onClick={() => {
                  dispatchLayout({ type: "focus", id: session.key });
                  setExpanded(false);
                }}
              >
                <TerminalIcon size={16} />
                <span>
                  {session.profile.name}
                  <small>
                    {desktop ? statusName[session.status] : "布局演示"}
                    {layout.panes[session.key]?.floating ? " · 浮动" : ""}
                  </small>
                </span>
                <span className={`session-dot ${session.status}`} />
              </button>
              <button
                className="session-close"
                aria-label={`关闭 ${session.profile.name} ${index + 1}`}
                onClick={() =>
                  session.status === "exited"
                    ? closeSession(session.key)
                    : setClosing(session.key)
                }
              >
                <X size={12} />
              </button>
            </div>
          ))}
          {!sessions.length && (
            <div className="empty-sessions">
              {desktop ? "还没有终端会话" : "桌面客户端中可用"}
            </div>
          )}
        </div>
        <button
          className="nav-item new-floating"
          disabled={sessions.length >= 8}
          onClick={() => addSession(profiles[0], true)}
          title="新建浮动终端 · Ctrl Alt N"
        >
          <PanelsTopLeft size={16} /> 新建浮动终端
        </button>
        <div className="new-session-wrap">
          <button
            className="new-session"
            disabled={sessions.length >= 8}
            onClick={() => setMenu((value) => !value)}
          >
            <Plus size={15} /> 新建终端 <ChevronDown size={13} />
          </button>
          {menu && (
            <div className="profile-menu">
              {profiles.map((profile) => (
                <button key={profile.id} onClick={() => addSession(profile)}>
                  <TerminalIcon size={15} />
                  <span>
                    {profile.name}
                    <small>{profile.description}</small>
                  </span>
                </button>
              ))}
            </div>
          )}
        </div>
        <div className="section-label library-label">原位富媒体</div>
        <button
          className="nav-item"
          onClick={() => {
            const profile = profiles.find((item) => item.id === "nvim");
            if (profile) {
              setPreview(false);
              addSession(profile);
            } else showNotice("请在桌面版中打开真实 Neovim 原位示例。");
          }}
        >
          <Braces size={16} /> 原位编辑示例 <ArrowUpRight size={13} />
        </button>
        <button
          className={`nav-item ${doc.id === "welcome" ? "chosen" : ""}`}
          onClick={() => changeDoc(welcome)}
        >
          <FileText size={16} /> 欢迎使用 <span>01</span>
        </button>
        <button
          className={`nav-item ${doc.id === "formula" ? "chosen" : ""}`}
          onClick={() => changeDoc(formula)}
        >
          <Braces size={16} /> 公式示例 <span>02</span>
        </button>
        <button className="nav-item" onClick={() => void openFile()}>
          <FolderOpen size={16} /> 打开本地文件 <ArrowUpRight size={13} />
        </button>
        <div className="sidebar-bottom">
          <div className="local-note">
            <span className="online-dot" /> 本地运行
            <small>无账户 · 无遥测 · 无上传</small>
          </div>
          <button className="help-trigger" onClick={() => setHelp(true)}>
            <CircleHelp size={16} /> 使用指南 <span>v0.10.0</span>
          </button>
        </div>
      </aside>
      <main className="main-area">
        <header className="topbar">
          <div className="breadcrumb">
            工作台 <span>/</span> <b>探索与构建</b>
          </div>
          <div className="toolbar">
            <span className="build-badge">EARLY ACCESS</span>
            <button
              className="icon-button"
              aria-label="显示或隐藏预览"
              title="显示或隐藏预览 · Ctrl Shift B"
              onClick={() => {
                setPreview((value) => !value);
                setExpanded(false);
              }}
            >
              <PanelRight size={17} />
            </button>
            <button
              className="open-button"
              onClick={() => void openFile()}
              disabled={loading}
            >
              <FolderOpen size={14} />
              {loading ? "正在读取…" : "打开文件"}
              <kbd>⌃ O</kbd>
            </button>
          </div>
        </header>
        <div className="workspace-intro">
          <div>
            <div className="eyebrow">A LITTLE MORE THAN A TERMINAL</div>
            <h1>思路，不止于字符。</h1>
            <p>你的命令行，和它创造的一切。</p>
          </div>
          <div className="intro-decoration" aria-hidden="true">
            <span>⌘</span>
            <span className="decoration-divider" />
            <span>ƒx</span>
          </div>
        </div>
        <div
          ref={workspace}
          className={`workspace ${expanded && preview ? "expanded" : ""}`}
          style={{ "--terminal-width": `${split}%` } as React.CSSProperties}
        >
          <section
            className="terminal-pane"
            style={
              expanded && preview
                ? { display: "none" }
                : !preview
                  ? { flex: 1 }
                  : undefined
            }
            aria-label="终端工作区"
          >
            <WorkspaceTabs
              renameToken={renameToken}
              onRenameEnd={() => handles.current.get(active)?.focus()}
              layout={layout}
              dispatch={dispatchLayout}
              onSave={saveLayout}
              onRestore={restoreLayout}
              onForget={() => {
                try {
                  localStorage.removeItem(LAYOUT_STORAGE_KEY);
                  showNotice(
                    "已清除保存的布局；当前会话不变，下次启动使用默认终端。",
                  );
                } catch (error) {
                  showNotice(String(error));
                }
              }}
              onClose={(id) =>
                Object.values(layout.panes).some(
                  (pane) => pane.workspace === id,
                )
                  ? setClosingWorkspace(id)
                  : closeWorkspace(id)
              }
            />
            <div className="pane-heading">
              <span>
                <TerminalIcon size={15} />
                <b>{current?.profile.name ?? "终端"}</b>
                <span className={`session-dot ${current?.status ?? ""}`} />
              </span>
              <div className="toolbar">
                <button
                  className="icon-button"
                  disabled={sessions.length >= 8}
                  aria-label="左右分屏"
                  title="左右分屏 · Ctrl Alt V"
                  onClick={() =>
                    addSession(current?.profile ?? profiles[0], false, "x")
                  }
                >
                  <Columns2 size={14} />
                </button>
                <button
                  className="icon-button"
                  disabled={sessions.length >= 8}
                  aria-label="上下分屏"
                  title="上下分屏 · Ctrl Alt S"
                  onClick={() =>
                    addSession(current?.profile ?? profiles[0], false, "y")
                  }
                >
                  <Rows2 size={14} />
                </button>
                <button
                  className="icon-button"
                  disabled={!active}
                  title="浮动 / 停靠当前终端 · Ctrl Alt F"
                  aria-label="浮动或停靠当前终端"
                  onClick={() => dispatchLayout({ type: "toggle", id: active })}
                >
                  <PanelsTopLeft size={14} />
                </button>
                <button
                  className="icon-button"
                  disabled={!currentWorkspaceLayout.order.length}
                  title="显示 / 隐藏浮动窗口 · Ctrl Alt H"
                  aria-label={
                    currentWorkspaceLayout.shown
                      ? "隐藏浮动窗口"
                      : "显示浮动窗口"
                  }
                  onClick={() => dispatchLayout({ type: "visibility" })}
                >
                  {currentWorkspaceLayout.shown ? (
                    <EyeOff size={14} />
                  ) : (
                    <Eye size={14} />
                  )}
                </button>
                <button
                  className="icon-button"
                  title="终端搜索 · Ctrl Shift F"
                  aria-label="搜索终端"
                  onClick={() => setSearching((value) => !value)}
                >
                  <Search size={14} />
                </button>
                <button
                  className="icon-button"
                  title="缩小字体"
                  aria-label="缩小字体"
                  onClick={() =>
                    setFontSize((value) => Math.max(10, value - 1))
                  }
                >
                  <Minus size={14} />
                </button>
                <button
                  className="icon-button"
                  title="放大字体"
                  aria-label="放大字体"
                  onClick={() =>
                    setFontSize((value) => Math.min(24, value + 1))
                  }
                >
                  <Plus size={14} />
                </button>
              </div>
            </div>
            <div className="terminal-meta">
              <span>
                {current
                  ? current.profile.description
                  : desktop
                    ? "准备就绪"
                    : "浏览器预览 · 终端需要桌面客户端"}
              </span>
              {layout.workspaces.length > 1 && (
                <select
                  aria-label="移动当前终端到工作区"
                  title="移动会话到另一个工作区，不重启进程"
                  disabled={!active}
                  value={layout.workspace}
                  onChange={(e) =>
                    dispatchLayout({
                      type: "move",
                      id: active,
                      workspace: e.target.value,
                    })
                  }
                >
                  {layout.workspaces.map((item) => (
                    <option key={item.id} value={item.id}>
                      {item.name}
                    </option>
                  ))}
                </select>
              )}
              <button onClick={previewSelection}>
                <Copy size={12} /> 预览所选
              </button>
            </div>
            {searching && (
              <form
                className="terminal-search"
                onSubmit={(e) => {
                  e.preventDefault();
                  if (!handles.current.get(active)?.find(query))
                    showNotice("没有找到匹配文本");
                }}
              >
                <Search size={14} />
                <input
                  autoFocus
                  aria-label="终端搜索文本"
                  value={query}
                  onChange={(e) => setQuery(e.target.value)}
                  placeholder="搜索滚动缓冲区…"
                />
                <button type="submit">查找</button>
                <button
                  type="button"
                  aria-label="关闭搜索"
                  onClick={() => setSearching(false)}
                >
                  <X size={14} />
                </button>
              </form>
            )}
            <div className="terminal-stack" ref={terminalStack}>
              {sessions.map((session) => (
                <TerminalWindow
                  key={session.key}
                  id={session.key}
                  title={`${session.profile.name} ${sessions.indexOf(session) + 1}`}
                  status={session.status}
                  layout={layout}
                  tiledRect={geometry.panes[session.key]}
                  dispatch={dispatchLayout}
                  onClose={() =>
                    session.status === "exited" || !desktop
                      ? closeSession(session.key)
                      : setClosing(session.key)
                  }
                >
                  {desktop ? (
                    <TerminalPane
                      ref={(handle) => {
                        if (handle) handles.current.set(session.key, handle);
                        else handles.current.delete(session.key);
                      }}
                      profile={session.profile.id}
                      sixel={session.profile.sixel}
                      fontSize={fontSize}
                      active={
                        session.key === active &&
                        !(expanded && preview) &&
                        !help &&
                        !palette &&
                        !closing &&
                        !closingWorkspace &&
                        !searching
                      }
                      visible={
                        !(expanded && preview) &&
                        paneVisible(layout, session.key)
                      }
                      onExit={() => closeSession(session.key)}
                      onStatus={(status, detail) =>
                        setSessions((items) =>
                          items.map((item) =>
                            item.key === session.key
                              ? { ...item, status, detail }
                              : item,
                          ),
                        )
                      }
                    />
                  ) : (
                    <div className="browser-terminal-demo">
                      <TerminalIcon size={28} />
                      <strong>{session.profile.name}</strong>
                      <p>窗口布局演示 · 未运行 Shell</p>
                      <p>
                        拖动标题栏、拖动边缘缩放，或双击标题栏最大化。
                        <br />
                        桌面版中的每个窗口均为独立的真实终端。
                      </p>
                    </div>
                  )}
                </TerminalWindow>
              ))}
              {!currentWorkspaceLayout.zoomed &&
                geometry.dividers.map((divider) => (
                  <SplitDivider
                    key={divider.id}
                    divider={divider}
                    dispatch={dispatchLayout}
                  />
                ))}
              {!currentWorkspaceLayout.root && (
                <div className="terminal-empty">
                  <div className="empty-icon">
                    <TerminalIcon size={27} />
                  </div>
                  <h2>{desktop ? "开启一个新会话" : "为真实终端而生"}</h2>
                  <p>
                    {desktop
                      ? "选择一个 Shell，从这里开始。"
                      : "这是浏览器中的界面预览。\n在桌面客户端连接 PowerShell 或 WSL。"}
                  </p>
                  <button
                    className="primary-button"
                    onClick={() =>
                      compact
                        ? addSession(profiles[0])
                        : desktop
                          ? setMenu(true)
                          : setHelp(true)
                    }
                  >
                    {desktop ? <Plus size={15} /> : <ArrowUpRight size={15} />}
                    {compact || desktop ? "新建终端" : "桌面运行指南"}
                  </button>
                  <div className="terminal-features">
                    <span>ANSI 真彩色</span>
                    <span>独立浮动窗口</span>
                    <span>Kitty / SIXEL</span>
                  </div>
                  <div className="empty-code">
                    <span>01</span>
                    <code>你的工具，依然是你的工具。</code>
                    <span>02</span>
                    <code>nvim · yazi · opencode</code>
                  </div>
                  <small className="compatibility-note">
                    具体 TUI 兼容性仍需逐项验证
                  </small>
                </div>
              )}
            </div>
            <div className="key-status" aria-label="窗口快捷键状态">
              <button
                className="mode-badge"
                onClick={() =>
                  setKeyMode(keyMode === "locked" ? "normal" : "locked")
                }
                title="Ctrl G · 锁定/解锁窗口快捷键"
              >
                {keyMode === "locked" ? "透传" : keyMode.toUpperCase()}
              </button>
              <span className="mode-hint" title={modeHints[keyMode]}>
                {modeHints[keyMode]}
              </span>
              <button onClick={() => setHelp(true)} title="Ctrl Shift ?">
                快捷键
              </button>
              <button onClick={() => setPalette(true)} title="Ctrl Shift P">
                操作
              </button>
              <button
                onClick={() => setCompact((value) => !value)}
                title="Ctrl Shift H"
              >
                {compact ? "完整界面" : "精简界面"}
              </button>
            </div>
            <div className="terminal-bottom">
              <span>
                <span className="online-dot" />{" "}
                {current ? statusName[current.status] : "LOCAL FIRST"}
              </span>
              <span>
                UTF-8 <i /> {fontSize}px <i /> xterm.js
              </span>
            </div>
            {current?.detail && (
              <div className="session-error">{current.detail}</div>
            )}
          </section>
          {preview && !expanded && (
            <div
              className="split-handle"
              role="separator"
              aria-label="调整分屏宽度"
              aria-orientation="vertical"
              aria-valuenow={split}
              tabIndex={0}
              onKeyDown={(e) => {
                if (e.key === "ArrowLeft")
                  setSplit((value) => Math.max(28, value - 2));
                if (e.key === "ArrowRight")
                  setSplit((value) => Math.min(70, value + 2));
              }}
              onPointerDown={(e) => {
                e.currentTarget.setPointerCapture(e.pointerId);
              }}
              onPointerMove={(e) => {
                if (
                  !e.currentTarget.hasPointerCapture(e.pointerId) ||
                  !workspace.current
                )
                  return;
                const rect = workspace.current.getBoundingClientRect();
                setSplit(
                  Math.min(
                    70,
                    Math.max(28, ((e.clientX - rect.left) / rect.width) * 100),
                  ),
                );
              }}
            >
              <span />
            </div>
          )}
          {preview && (
            <PreviewPane
              doc={doc}
              expanded={expanded}
              onExpand={() => setExpanded((value) => !value)}
              onChange={(content) => setDoc((old) => ({ ...old, content }))}
              onNotice={showNotice}
            />
          )}
        </div>
        <footer className="app-footer">
          <span>
            <span className="footer-dot" />{" "}
            {desktop ? "桌面客户端" : "浏览器界面预览"}{" "}
            <span className="footer-divider">/</span> 一处工作，两种视野
          </span>
          <button onClick={() => setPalette(true)}>
            <Command size={12} /> 快捷操作 <kbd>Ctrl Shift P</kbd>
          </button>
        </footer>
      </main>
      <input
        ref={fileInput}
        type="file"
        className="hidden-input"
        aria-label="选择本地预览文件"
        accept=".md,.markdown,.txt,.tex,.latex,.png,.jpg,.jpeg,.gif,.webp,.svg,.mp4,.m4v,.webm,.ogg,.ogv"
        onChange={(e) => {
          const file = e.target.files?.[0];
          if (file) void readBrowserFile(file);
          e.currentTarget.value = "";
        }}
      />
      {notice && (
        <div className="toast" role="status">
          <Check size={16} />
          <span>{notice}</span>
          <button
            className="icon-button"
            aria-label="关闭通知"
            onClick={() => setNotice("")}
          >
            <X size={13} />
          </button>
        </div>
      )}
      {help && (
        <div className="modal-backdrop" onClick={() => setHelp(false)}>
          <section
            className="modal"
            role="dialog"
            aria-modal="true"
            aria-label="使用指南"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="modal-title">
              <span className="brand-mark">✳</span>
              <h2>你好，Lumen。</h2>
              <button
                className="icon-button"
                aria-label="关闭使用指南"
                onClick={() => setHelp(false)}
              >
                <X size={18} />
              </button>
            </div>
            <p>真实终端，加上与编辑位置对齐的公式和图片。</p>
            <h3>独立浮动终端</h3>
            <p>
              点击「新建浮动终端」，或用终端标题栏按钮将当前会话切换为浮动窗。拖动标题栏移动，拖动八个边缘和角缩放，双击标题栏最大化或还原。隐藏、停靠和重新显示不会重启进程；关闭窗口才会结束会话。
            </p>
            <h3>平铺、标签页与布局</h3>
            <p>
              先选中一个窗格，用「左右分屏 /
              上下分屏」继续嵌套切分；拖动分隔条调整比例。双击窗格标题栏可最大化或还原。顶部标签页可创建、切换、重命名；「移动当前终端到工作区」保留进程并转移窗格。
            </p>
            <p>
              「保存布局」记录各标签页、分屏比例、浮窗和 Shell
              类型；下次启动新建进程恢复布局，不恢复命令、工作目录或编辑状态。本次运行内「恢复布局」复用现有会话，多余会话保留为浮窗。删除保存记录不会关闭当前会话。
            </p>
            <h3>体验原位渲染</h3>
            <p>
              在 Lumen 的 PowerShell 或 CMD 中直接输入 nvim 或 nvim notes.md，
              即可启动随包 Neovim 并加载公式和图片插件。默认不加载系统 Neovim
              配置。 退出编辑器后回到原来的终端；:w 保存，:q 退出。
            </p>
            <p>
              点击「原位编辑示例」启动真实 Neovim。按 i 编辑源码，按 Esc
              显示公式；输入 :18 并回车，再按 zt 查看图片。使用 :e 文件路径
              打开自己的文档。
            </p>
            <h3>运行桌面版本</h3>
            <pre>
              npm install
              <br />
              npm run desktop
            </pre>
            <p>
              需要 Rust、Windows C++ 构建工具与 WebView2。已构建的 exe
              可直接运行，无需 Node.js。
            </p>
            <h3>快捷键</h3>
            <p>
              默认精简界面占满客户区；Ctrl Shift H
              切换完整界面。以下窗口操作采用 Zellij
              默认键位：先按组合键，松开后再按字母。Esc / Enter 退出模式。
            </p>
            <dl>
              <dt>窗格模式</dt>
              <dd>Ctrl P → r 右分屏 / d 下分屏 / n 新窗格</dd>
              <dt>窗格操作</dt>
              <dd>Ctrl P → hjkl 焦点 / x 关闭 / f 最大化</dd>
              <dt>浮窗</dt>
              <dd>Alt F 或 Ctrl P → w 显隐（没有时创建）</dd>
              <dt>浮动 / 平铺</dt>
              <dd>Ctrl P → e（保留进程）</dd>
              <dt>标题条</dt>
              <dd>Ctrl P → z 显示 / 隐藏平铺标题</dd>
              <dt>标签模式</dt>
              <dd>Ctrl T → n 新建 / x 关闭 / r 重命名 / 1–8 直达 / h,l 切换</dd>
              <dt>缩放模式</dt>
              <dd>Ctrl N → hjkl 向该边扩大 / Shift hjkl 缩小 / +/- 缩放</dd>
              <dt>移动模式</dt>
              <dd>Ctrl H → hjkl 移动窗格 / n,p 下一、上一位置</dd>
              <dt>直接操作</dt>
              <dd>
                Alt N 新窗格 / Alt hjkl 焦点 / Alt +/- 缩放 / Alt i,o 标签排序
              </dd>
              <dt>按键透传</dt>
              <dd>Ctrl G 开关；透传时除 Ctrl G 外均交给终端</dd>
              <dt>保存布局</dt>
              <dd>Ctrl Shift S；恢复布局使用顶栏按钮或快捷操作</dd>
            </dl>
            <p>
              关闭需 Enter 确认、Esc 取消。仅对齐窗口管理键位，不是完整
              Zellij：没有会话 detach、同步输入、插件或堆叠布局。Ctrl O
              仍用于打开文件。缩放在可用空间和最小尺寸内进行。
            </p>
            <h3>原有快捷键仍可用</h3>
            <dl>
              <dt>打开文件</dt>
              <dd>Ctrl O</dd>
              <dt>新建默认终端</dt>
              <dd>Ctrl Shift T</dd>
              <dt>新建浮动终端</dt>
              <dd>Ctrl Alt N</dd>
              <dt>左右 / 上下分屏</dt>
              <dd>Ctrl Alt V / S</dd>
              <dt>新建工作区</dt>
              <dd>Ctrl Alt T</dd>
              <dt>浮动 / 停靠当前终端</dt>
              <dd>Ctrl Alt F</dd>
              <dt>隐藏 / 显示浮动窗口</dt>
              <dd>Ctrl Alt H</dd>
              <dt>切换可见终端</dt>
              <dd>Ctrl Alt ← / →</dd>
              <dt>切换预览</dt>
              <dd>Ctrl Shift B</dd>
              <dt>搜索终端</dt>
              <dd>Ctrl Shift F</dd>
              <dt>快捷操作</dt>
              <dd>Ctrl Shift P</dd>
            </dl>
            <p className="help-note">
              原位渲染需要配套插件，目前支持独立块公式和本地图片行，不执行
              HTML、不读取远程图片。视频目前仅支持侧栏预览；SSH
              管理和跨重启会话恢复尚未提供。
            </p>
          </section>
        </div>
      )}
      {palette && (
        <div
          className="modal-backdrop palette-backdrop"
          onClick={() => setPalette(false)}
        >
          <section
            className="command-palette"
            role="dialog"
            aria-modal="true"
            aria-label="快捷操作"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="palette-heading">
              <Command size={17} /> 快捷操作{" "}
              <button
                className="icon-button"
                aria-label="关闭快捷操作"
                onClick={() => setPalette(false)}
              >
                <X size={16} />
              </button>
            </div>
            {[
              {
                icon: PanelsTopLeft,
                label: compact ? "显示完整界面" : "使用精简界面",
                action: () => setCompact((value) => !value),
                key: "Ctrl Shift H",
              },
              {
                icon: PanelsTopLeft,
                label: "保存当前布局",
                action: saveLayout,
                key: "Ctrl Shift S",
              },
              {
                icon: PanelsTopLeft,
                label: "恢复已保存布局",
                action: restoreLayout,
                key: "Layout",
              },
              ...profiles.map((profile) => ({
                icon: TerminalIcon,
                label: `启动 ${profile.name}`,
                action: () => addSession(profile),
                key: profile.id,
              })),
              {
                icon: Plus,
                label: "增大终端字体",
                action: () => setFontSize((value) => Math.min(24, value + 1)),
                key: "Font +",
              },
              {
                icon: Minus,
                label: "减小终端字体",
                action: () => setFontSize((value) => Math.max(10, value - 1)),
                key: "Font −",
              },
              {
                icon: FolderOpen,
                label: "打开本地文件",
                action: () => void openFile(),
                key: "Ctrl O",
              },
              {
                icon: TerminalIcon,
                label: "新建默认终端",
                action: () => sessions.length < 8 && addSession(profiles[0]),
                key: "Ctrl Shift T",
              },
              {
                icon: Braces,
                label: "查看公式示例",
                action: () => changeDoc(formula),
                key: "LaTeX",
              },
              {
                icon: PanelsTopLeft,
                label: "新建浮动终端",
                action: () => addSession(profiles[0], true),
                key: "Ctrl Alt N",
              },
              {
                icon: PanelsTopLeft,
                label: "浮动 / 停靠当前终端",
                action: () => dispatchLayout({ type: "toggle", id: active }),
                key: "Ctrl Alt F",
              },
              {
                icon: Eye,
                label: "隐藏 / 显示浮动窗口",
                action: () =>
                  currentWorkspaceLayout.order.length
                    ? dispatchLayout({ type: "visibility" })
                    : addSession(profiles[0], true),
                key: "Ctrl Alt H",
              },
              {
                icon: PanelRight,
                label: "显示 / 隐藏预览",
                action: () => {
                  setPreview((value) => !value);
                  setExpanded(false);
                },
                key: "Ctrl Shift B",
              },
              {
                icon: Maximize2,
                label: "清空当前终端显示",
                action: () => handles.current.get(active)?.clear(),
                key: "Clear",
              },
              {
                icon: Image,
                label: "使用指南",
                action: () => setHelp(true),
                key: "?",
              },
            ].map((item) => (
              <button
                key={item.label}
                onClick={() => {
                  setPalette(false);
                  item.action();
                }}
              >
                <item.icon size={16} />
                <span>{item.label}</span>
                <kbd>{item.key}</kbd>
              </button>
            ))}
          </section>
        </div>
      )}
      {closing && (
        <div className="modal-backdrop">
          <section
            className="modal confirm"
            role="dialog"
            aria-modal="true"
            aria-label="关闭终端确认"
          >
            <h2>关闭这个终端？</h2>
            <p>会话中的 Shell 和相关进程会被终止。请先保存正在编辑的内容。</p>
            <div className="confirm-actions">
              <button
                className="secondary-button"
                onClick={() => setClosing(null)}
              >
                取消
              </button>
              <button
                className="danger-button"
                autoFocus
                onClick={() => closeSession(closing)}
              >
                结束会话
              </button>
            </div>
          </section>
        </div>
      )}
      {closingWorkspace && (
        <div className="modal-backdrop">
          <section
            className="modal confirm"
            role="dialog"
            aria-modal="true"
            aria-label="关闭工作区确认"
          >
            <h2>关闭整个工作区？</h2>
            <p>
              将结束此工作区中的{" "}
              {
                Object.values(layout.panes).filter(
                  (pane) => pane.workspace === closingWorkspace,
                ).length
              }{" "}
              个会话和相关进程。其他工作区继续运行。请先保存编辑内容。
            </p>
            <div className="confirm-actions">
              <button
                className="secondary-button"
                onClick={() => setClosingWorkspace(null)}
              >
                取消
              </button>
              <button
                className="danger-button"
                autoFocus
                onClick={() => closeWorkspace(closingWorkspace)}
              >
                关闭工作区并结束会话
              </button>
            </div>
          </section>
        </div>
      )}
    </div>
  );
}
