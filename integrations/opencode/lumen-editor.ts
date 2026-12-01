// Local draft-only bridge. Reuses the pane's private media directory; no server,
// model requests, shared OpenCode service credentials, or persistent editor state.
import fs from "node:fs"
import path from "node:path"
import { randomUUID } from "node:crypto"

export const MAX_CONTEXT_BYTES = 64 * 1024
export const MAX_REQUEST_BYTES = 256 * 1024
const requestName = /^[a-f0-9]{32}\.json$/
type Position = { line: number; byteColumn: number; column: number; offset: number }
type Range = { start: Position; end: Position; text: string }
export type EditorContext = {
  v: 1; id: string; target: string; createdAt: number; cwd: string; file: string
  filetype: string; modified: boolean; selection: string; ranges: Range[]
}
export type EditorTarget = { directory: string; title: string; ready: boolean }
export function canonicalDirectory(value: string): string {
  let result = fs.realpathSync.native(value).replaceAll("\\", "/")
  if (result !== "/" && !/^[a-zA-Z]:\/$/.test(result)) result = result.replace(/\/$/, "")
  return process.platform === "win32" ? result.toLowerCase() : result
}
function position(value: any): value is Position {
  return value && [value.line, value.byteColumn, value.column].every(n => Number.isSafeInteger(n) && n > 0)
    && Number.isSafeInteger(value.offset) && value.offset >= 0
}
const visible = (text: string) => text.replace(/[\x00-\x08\x0b-\x1f\x7f]/g, c => `\\x${c.charCodeAt(0).toString(16).padStart(2, "0")}`)
export function formatEditorContext(value: unknown): string {
  const r = value as EditorContext
  if (!r || r.v !== 1 || !/^[a-f0-9]{32}$/.test(r.id) || typeof r.target !== "string"
    || !Number.isFinite(r.createdAt) || typeof r.cwd !== "string" || !path.isAbsolute(r.cwd)
    || typeof r.file !== "string" || !path.isAbsolute(r.file) || typeof r.filetype !== "string"
    || typeof r.modified !== "boolean" || !["character", "line", "block"].includes(r.selection)
    || !Array.isArray(r.ranges) || r.ranges.length === 0 || r.ranges.length > 1024) throw Error("Invalid editor context")
  const pieces = r.ranges.map(range => {
    if (!position(range.start) || !position(range.end) || typeof range.text !== "string"
      || range.end.line < range.start.line) throw Error("Invalid selection range")
    const start = range.start, end = range.end
    const text = visible(range.text)
    let fenceLength = 3
    for (const match of text.matchAll(/`+/g)) fenceLength = Math.max(fenceLength, match[0].length + 1)
    const fence = "`".repeat(fenceLength)
    const language = /^[a-zA-Z0-9_+-]{0,40}$/.test(r.filetype) ? r.filetype : ""
    return `L${start.line}:C${start.column}–L${end.line}:C${end.column} (UTF-8 byte columns ${start.byteColumn}–${end.byteColumn}; virtual offsets ${start.offset}–${end.offset})\n${fence}${language}\n${text}\n${fence}`
  })
  const text = `[Neovim context: ${r.selection}; ${r.modified ? "unsaved buffer snapshot" : "buffer snapshot"}]\nFile: ${JSON.stringify(r.file)}\nPositions: 1-based, inclusive; C counts Unicode code points.\n${pieces.join("\n\n")}\n\n`
  if (Buffer.byteLength(text) > MAX_CONTEXT_BYTES) throw Error("Selection exceeds 64 KiB; select a smaller range")
  return text
}

export function createEditorBridge(options: {
  directory: string
  state: () => EditorTarget
  append: (text: string) => boolean
  now?: () => number
}) {
  const root = fs.realpathSync.native(options.directory)
  const id = randomUUID().replaceAll("-", "")
  const inboxName = `lcode-editor-${id}`
  const inbox = path.join(root, inboxName)
  const descriptor = path.join(root, "lcode-editor.json")
  const temporary = path.join(root, `lcode-editor-${id}.tmp`)
  fs.mkdirSync(inbox, { mode: 0o700 })
  const now = options.now ?? Date.now
  const seen = new Map<string, { ack: object; at: number }>()
  let disposed = false, lastState = "", updatedAt = 0
  function publish() {
    const state = options.state()
    const directory = canonicalDirectory(state.directory)
    const data = { v: 1, id, pid: process.pid, inbox: inboxName, cwd: directory, title: state.title.slice(0, 160), ready: state.ready }
    const serialized = JSON.stringify(data)
    if (serialized === lastState && now() - updatedAt < 2000) return
    fs.writeFileSync(temporary, JSON.stringify({ ...data, updatedAt: now() }), { mode: 0o600 })
    fs.renameSync(temporary, descriptor)
    updatedAt = now(); lastState = serialized
  }
  function tick() {
    if (disposed) return
    publish()
    for (const name of fs.readdirSync(inbox).filter(n => requestName.test(n)).sort().slice(0, 8)) {
      const request = path.join(inbox, name), requestID = name.slice(0, -5)
      let record = seen.get(requestID)
      if (!record) {
        let ack: object
        try {
          const info = fs.lstatSync(request)
          if (!info.isFile() || info.size > MAX_REQUEST_BYTES) throw Error("Invalid context file or size")
          const value = JSON.parse(fs.readFileSync(request, "utf8")) as EditorContext
          if (value.id !== requestID || value.target !== id || Math.abs(now() - value.createdAt) > 15000) throw Error("Context expired or target changed")
          const text = formatEditorContext(value)
          const current = options.state()
          if (canonicalDirectory(value.cwd) !== canonicalDirectory(current.directory)) throw Error("lcode working directory changed")
          if (!current.ready || !options.append(text)) throw Error("Focus lcode's normal input and close its dialogs first")
          ack = { v: 1, id: requestID, ok: true }
        } catch (error) {
          ack = { v: 1, id: requestID, ok: false, error: error instanceof Error ? error.message : "Context rejected" }
        }
        record = { ack, at: now() }; seen.set(requestID, record)
      }
      // Record before acknowledging: a transient write failure must not append twice.
      const ackPath = path.join(inbox, `${requestID}.ack.json`)
      fs.writeFileSync(`${ackPath}.tmp`, JSON.stringify(record.ack), { mode: 0o600 })
      fs.renameSync(`${ackPath}.tmp`, ackPath)
      fs.unlinkSync(request)
    }
    for (const [key, record] of seen) if (now() - record.at > 30000) {
      fs.rmSync(path.join(inbox, `${key}.ack.json`), { force: true }); seen.delete(key)
    }
  }
  tick()
  return {
    id, inbox, descriptor, tick,
    dispose() {
      if (disposed) return
      disposed = true
      try { if (JSON.parse(fs.readFileSync(descriptor, "utf8")).id === id) fs.unlinkSync(descriptor) } catch {}
      fs.rmSync(temporary, { force: true })
      // This unique directory was created above, never taken from an incoming request.
      fs.rmSync(inbox, { recursive: true, force: true })
    },
  }
}

export function startLumenEditorBridge(state: () => EditorTarget, append: (text: string) => boolean): () => void {
  if (process.env.TERM_PROGRAM !== "LumenIced" || !process.env.LUMEN_RICH_RENDERER || !process.env.LUMEN_MEDIA_DIR) return () => {}
  let bridge: ReturnType<typeof createEditorBridge>
  try { bridge = createEditorBridge({ directory: process.env.LUMEN_MEDIA_DIR, state, append }) }
  catch { return () => {} }
  const timer = setInterval(() => { try { bridge.tick() } catch {} }, 100)
  timer.unref()
  return () => { clearInterval(timer); bridge.dispose() }
}
