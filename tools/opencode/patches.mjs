// Rendering, process ownership and upstream build changes have separate owners.
export const presentation = [
  {id:'display.import',file:'packages/tui/src/routes/session/message-parts.tsx',
   prepend:'import { createLumenMarkdownRenderer, enabled as lumenEnabled } from "../../plugin/lumen-markdown"\n'},
  {id:'display.adapter',file:'packages/tui/src/routes/session/message-parts.tsx',scopeAfter:'export function TextPart(',
   before:'  const plugins = usePlugin()',
   after:'  const plugins = usePlugin()\n  const lumen = createLumenMarkdownRenderer(useRenderer(), () => theme.markdown.text, plugins.markdown, () => theme.background.base)'},
  {id:'display.markdown',file:'packages/tui/src/routes/session/message-parts.tsx',scopeAfter:'export function TextPart(',
   before:'renderBlock={plugins.markdown()}',after:'renderBlock={lumen}\n        extensions={lumenEnabled ? ["math"] : undefined}'},
];
export const lifecycle = [
  {id:'ownership.console',file:'packages/cli/src/index.ts',
   before:'[process.stdout, process.stderr].map((stream)',
   after:'[process.stdout, process.stderr].filter((stream) => !stream.isTTY).map((stream)'},
  {id:'ownership.receipt',file:'packages/tui/src/app.tsx',
   before:'    if (text) process.stdout.write(text + "\\n")',
   after:'    if (text) process.stdout.write(text + "\\n")\n    // Signal only normal TUI completion, after scoped UI/session cleanup.\n    if (result.reason === undefined && process.env.LUMEN_OPENCODE_EXIT_FILE)\n      require("node:fs").writeFileSync(process.env.LUMEN_OPENCODE_EXIT_FILE, "normal-tui-exit")'},
  {id:'ownership.stdin',file:'packages/cli/src/services/standalone.ts',
   before:'    const output = yield* Deferred.await(readyLine)',
   after:'    // Lumen: close ownership lease before cancelling the stdout reader.\n    yield* Effect.addFinalizer(() => Stream.empty.pipe(Stream.run(proc.stdin), Effect.timeoutOption("1 second"), Effect.asVoid))\n    const output = yield* Deferred.await(readyLine)'},
];
export const service = [
  {id:'service.reuse',file:'packages/cli/src/commands/handlers/default.ts',
   before:'      mismatch: "replace",',
   after:'      // Lumen: reuse the configured service without replacing it.\n      mismatch: process.env.LUMEN_RICH_RENDERER ? "ignore" : "replace",\n      autostart: process.env.LUMEN_RICH_RENDERER ? false : undefined,'},
  {id:'service.fallback',file:'packages/cli/src/services/server-connection.ts',
   before:'if (!endpoint) return { endpoint: yield* start(), standalone: true } satisfies Resolved',
   after:'if (!endpoint) return { endpoint: yield* start({ env: ServiceConfig.processEnv((yield* ServiceConfig.read()).env) }), standalone: true } satisfies Resolved'},
  {id:'service.environment-type',file:'packages/cli/src/services/standalone.ts',
   before:'readonly command?: ReadonlyArray<string>',
   after:'readonly command?: ReadonlyArray<string>\n  readonly env?: Record<string, string>'},
  {id:'service.environment',file:'packages/cli/src/services/standalone.ts',
   before:'env: { OPENCODE_PASSWORD: password }',after:'env: { ...options.env, OPENCODE_PASSWORD: password }'},
];
export const build = [
  {id:'build.tsconfig',file:'packages/cli/script/build.ts',
   before:'tsconfig: "./tsconfig.json"',after:'tsconfig: "../../lumen.tsconfig.json"'},
];
export const editor = [
  {id:'editor.import',file:'packages/tui/src/app.tsx',
   prepend:'import { startLumenEditorBridge } from "./plugin/lumen-editor"\n'},
  {id:'editor.bridge',file:'packages/tui/src/app.tsx',
   before:'  const promptRef = usePromptRef()',
   after:'  const promptRef = usePromptRef()\n  onMount(() => onCleanup(startLumenEditorBridge(\n    () => ({ directory: location.current?.directory ?? data.location.default().directory, title: route.data.type === "session" ? (data.session.get(route.data.sessionID)?.title ?? route.data.sessionID) : "New session", ready: dialog.stack.length === 0 && promptRef.current?.focused === true && promptRef.current?.mode === "normal" }),\n    text => promptRef.current?.appendEditorContext?.(text) ?? false,\n  )))'},
  {id:'editor.prompt-type',file:'packages/tui/src/component/prompt/index.tsx',
   before:'  set(prompt: PromptInfo): void',
   after:'  set(prompt: PromptInfo): void\n  appendEditorContext?(text: string): boolean'},
  {id:'editor.prompt-append',file:'packages/tui/src/component/prompt/index.tsx',scopeAfter:'  const ref: PromptRef = {',
   before:'    set(prompt) {',
   after:'    appendEditorContext(text) {\n      if (disabled() || store.mode !== "normal" || dialog.stack.length || !input || input.isDestroyed) return false\n      input.gotoBufferEnd()\n      input.insertText((input.plainText ? "\\n\\n" : "") + text)\n      input.gotoBufferEnd()\n      input.focus()\n      return true\n    },\n    set(prompt) {'},
];
export const navigation = [
  {id:'navigation.import',file:'packages/tui/src/routes/session/index.tsx',
   prepend:'import { createLumenJump } from "../../plugin/lumen-editor-jump"\n'},
  {id:'navigation.command',file:'packages/tui/src/routes/session/index.tsx',
   before:'  const globalCommands = [',
   after:[
     '  const lumenJump = createLumenJump({',
     '    directory: () => location()?.directory ?? data.location.default().directory,',
     '    scroll: () => scroll,',
     '    parts: () => findParts(visibleRows(), id => data.session.message.get(route.sessionID, id))',
     '      .filter(part => part.partID !== "message")',
     '      .map(part => ({ text: part.text, node: () => anchors.get({ type: "part", ref: part })?.node })),',
     '    dialog, error: error => toast.error(error),',
     '  })',
     '  Keymap.createLayer(() => ({',
     '    mode: "global", priority: 15,',
     '    enabled: () => !!process.env.LUMEN_EDITOR_SCOPE && dialog.stack.length === 0,',
     '    commands: [{ id: "lumen.neovim.jump", group: "Session", title: "Jump to Neovim", palette: true, bind: "alt+o", run: lumenJump }],',
     '  }))',
     '  const globalCommands = [',
   ].join('\n')},
];
export const patches = [...presentation,...lifecycle,...service,...build,...editor,...navigation];
