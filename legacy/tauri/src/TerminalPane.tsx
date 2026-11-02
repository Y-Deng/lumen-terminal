import { forwardRef, useEffect, useImperativeHandle, useRef } from "react";
import { Channel, invoke, isTauri } from "@tauri-apps/api/core";
import { Terminal } from "@xterm/xterm";
import { FitAddon } from "@xterm/addon-fit";
import { SearchAddon } from "@xterm/addon-search";
import { WebglAddon } from "@xterm/addon-webgl";
import { loadGraphics } from "./graphics";
import { RichAddon } from "./RichAddon";
import { outputCompletion } from "./output-completion";
import { sessionEnd, type SessionEndEvent } from "./session-end";
import { inputChunks, type SessionStatus } from "./model";
import "@xterm/xterm/css/xterm.css";

export interface TerminalHandle {
  focus(): void;
  clear(): void;
  selection(): string;
  find(text: string): boolean;
  releaseShortcut(): void;
}
interface Props {
  profile: string;
  sixel?: boolean;
  active: boolean;
  visible: boolean;
  fontSize: number;
  onStatus(status: SessionStatus, detail?: string): void;
  onExit(): void;
}
export const TerminalPane = forwardRef<TerminalHandle, Props>(
  function TerminalPane(props, ref) {
    const host = useRef<HTMLDivElement>(null);
    const terminal = useRef<Terminal | null>(null),
      fitRef = useRef<FitAddon | null>(null),
      search = useRef<SearchAddon | null>(null);
    const notify = useRef(props.onStatus);
    notify.current = props.onStatus;
    const exit = useRef(props.onExit);
    exit.current = props.onExit;
    const interactive = useRef(props.active && props.visible);
    interactive.current = props.active && props.visible;
    const resize = useRef<() => void>(() => {});
    const clearGraphics = useRef<() => void>(() => {});
    const shortcutReleases = useRef(new WeakSet<KeyboardEvent>());
    useImperativeHandle(
      ref,
      () => ({
        focus: () => terminal.current?.focus(),
        clear: () => {
          terminal.current?.clear();
          clearGraphics.current();
        },
        selection: () => terminal.current?.getSelection() ?? "",
        find: (text) => search.current?.findNext(text) ?? false,
        releaseShortcut: () => {
          // A workspace shortcut may move focus before the real keyup reaches
          // this textarea. xterm otherwise retains its keyDownSeen IME guard
          // and drops the first insertText when this pane is focused again.
          // Feed its public DOM handler a release, but never send it to the PTY.
          const release = new KeyboardEvent("keyup");
          shortcutReleases.current.add(release);
          terminal.current?.textarea?.dispatchEvent(release);
        },
      }),
      [],
    );
    useEffect(() => {
      if (!host.current || !isTauri()) return;
      let disposed = false,
        id: string | undefined,
        pendingAck = 0,
        ended = false;
      let failure: string | undefined;
      const pendingInput: { data: string; binary: boolean }[] = [];
      let writeQueue = Promise.resolve(),
        lastSize = "",
        resizeTimer: ReturnType<typeof setTimeout>;
      const term = new Terminal({
        cursorBlink: true,
        cursorStyle: "bar",
        fontFamily: '"Cascadia Code", "Cascadia Mono", Consolas, monospace',
        fontSize: props.fontSize,
        lineHeight: 1.22,
        scrollback: 5000,
        allowProposedApi: true,
        allowTransparency: true, // glyph atlas must not bake opaque backgrounds over negative-z images
        theme: {
          background: "#14181b",
          foreground: "#d6dedc",
          cursor: "#a8d7b5",
          selectionBackground: "#a8d7b53a",
          black: "#232c2e",
          red: "#e9958c",
          green: "#a8d7b5",
          yellow: "#dec294",
          blue: "#8caecf",
          magenta: "#c4a0cd",
          cyan: "#8fcac4",
          white: "#d6dedc",
          brightBlack: "#738481",
          brightWhite: "#ffffff",
        },
      });
      terminal.current = term;
      term.attachCustomKeyEventHandler(
        (event) => !shortcutReleases.current.has(event),
      );
      const fit = new FitAddon(),
        finder = new SearchAddon();
      fitRef.current = fit;
      search.current = finder;
      term.loadAddon(fit);
      term.loadAddon(finder);
      term.open(host.current);
      fit.fit();
      try {
        const webgl = new WebglAddon();
        webgl.onContextLoss(() => webgl.dispose());
        term.loadAddon(webgl);
      } catch {
        /* The built-in renderer is a supported fallback. */
      }
      const graphics = loadGraphics(
        term,
        async (path, medium, offset, size) => {
          const bytes = await invoke<ArrayBuffer>("read_graphics_resource", {
            path,
            medium,
            offset,
            size,
          });
          return new Uint8Array(bytes);
        },
        props.sixel,
      );
      clearGraphics.current = graphics.reset;
      const rich = new RichAddon();
      term.loadAddon(rich);
      function reportError(error: unknown) {
        // Input/resize IPC can race a successful exit after the backend has
        // already removed its session. Only a terminal error event is sticky.
        if (!disposed && !ended) notify.current("error", String(error));
      }
      function write(data: string, binary = false) {
        if (disposed || ended) return;
        if (!id) {
          pendingInput.push({ data, binary });
          return;
        }
        for (const chunk of inputChunks(data))
          writeQueue = writeQueue
            .then(() => {
              if (!disposed && !ended)
                return invoke<void>("write_session", {
                  id,
                  data: chunk,
                  binary,
                });
            })
            .catch(reportError);
      }
      const input = term.onData((data) => write(data));
      const binaryInput = term.onBinary((data) => write(data, true));
      function ack(bytes: number) {
        if (disposed) return;
        if (!id) pendingAck += bytes;
        else void invoke("ack_output", { id, bytes }).catch(() => {});
      }
      const onData = new Channel<ArrayBuffer>();
      onData.onmessage = (bytes) => {
        if (!disposed)
          term.write(
            new Uint8Array(bytes),
            outputCompletion(
              () => ack(bytes.byteLength),
              () => ended && !disposed,
              () => {
                rich.clear();
                graphics.reset();
              },
            ),
          );
      };
      const onEvent = new Channel<SessionEndEvent>();
      onEvent.onmessage = (event) => {
        ended = true;
        if (disposed) return;
        const result = sessionEnd(event, failure);
        if (result.action === "close") {
          rich.clear();
          graphics.reset();
          // App removes both the session and its layout leaf. Unmount owns PTY,
          // xterm and graphics disposal; never write to the terminal afterwards.
          exit.current();
          return;
        }
        if (result.status === "error") failure = result.detail;
        notify.current(result.status, result.detail);
        term.write(`\r\n\x1b[90m[${result.detail}]\x1b[0m\r\n`, () => {
          if (!disposed) {
            rich.clear();
            graphics.reset();
          }
        });
      };
      resize.current = () => {
        clearTimeout(resizeTimer);
        resizeTimer = setTimeout(() => {
          if (disposed || !host.current?.offsetWidth) return;
          fit.fit();
          const dimensions = `${term.cols}:${term.rows}`;
          if (id && !ended && dimensions !== lastSize) {
            lastSize = dimensions;
            void invoke("resize_session", {
              id,
              cols: Math.min(500, Math.max(2, term.cols)),
              rows: Math.min(300, Math.max(2, term.rows)),
            }).catch(reportError);
          }
        }, 60);
      };
      const observer = new ResizeObserver(() => resize.current());
      observer.observe(host.current);
      void graphics.ready
        .then(() =>
          disposed
            ? undefined
            : invoke<string>("create_session", {
                profile: props.profile,
                rows: Math.min(300, Math.max(2, term.rows)),
                cols: Math.min(500, Math.max(2, term.cols)),
                onData,
                onEvent,
              }),
        )
        .then((sessionId) => {
          if (!sessionId) return;
          id = sessionId;
          if (disposed) {
            void invoke("close_session", { id });
            return;
          }
          if (!ended) notify.current("running");
          if (pendingAck) {
            ack(pendingAck);
            pendingAck = 0;
          }
          for (const item of pendingInput.splice(0))
            write(item.data, item.binary);
          resize.current();
          if (interactive.current) term.focus();
        })
        .catch((error) => {
          reportError(error);
          if (!disposed) term.write(`\r\n无法启动终端：${String(error)}\r\n`);
        });
      return () => {
        disposed = true;
        observer.disconnect();
        clearTimeout(resizeTimer);
        input.dispose();
        binaryInput.dispose();
        term.dispose();
        terminal.current = null;
        if (id) void invoke("close_session", { id }).catch(() => {});
      };
      // Each pane owns exactly one PTY for its whole mounted lifetime.
      // eslint-disable-next-line react-hooks/exhaustive-deps
    }, [props.profile, props.sixel]);
    useEffect(() => {
      if (terminal.current) {
        terminal.current.options.fontSize = props.fontSize;
        resize.current();
      }
    }, [props.fontSize]);
    useEffect(() => {
      if (props.visible) resize.current();
      if (props.active && props.visible) terminal.current?.focus();
      else terminal.current?.blur();
    }, [props.active, props.visible]);
    return <div className="terminal-host" ref={host} aria-label="终端会话" />;
  },
);
