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

export function projectDirectory(directory: string): string {
  const start = canonicalDirectory(directory)
  let fallback: string | undefined
  for (let current = start; ;) {
    if ([".lumen-root", ".git"].some(marker => fs.existsSync(path.join(current, marker)))) return current
    if (!fallback && [".latexmkrc", "latexmkrc"].some(marker => fs.existsSync(path.join(current, marker)))) fallback = current
    const parent = path.dirname(current).replaceAll("\\", "/")
    if (parent === current || !parent) return fallback ?? start
    current = parent
  }
}

function inside(root: string, file: string) {
  return file === root || file.startsWith(root.endsWith("/") ? root : root + "/")
}
function position(value: any): value is Position {
  return value && [value.line, value.byteColumn, value.column].every(n => Number.isSafeInteger(n) && n > 0)
    && Number.isSafeInteger(value.offset) && value.offset >= 0
}
const visible = (text: string) => text.replace(/[\x00-\x08\x0b-\x1f\x7f]/g, c => `\\x${c.charCodeAt(0).toString(16).padStart(2, "0")}`)
export function formatEditorContext(value: unknown): string {
  const r = value as EditorContext
  if (r?.selection === "object") {
    const source = (value as { source?: unknown }).source
    if (r.v !== 1 || typeof source !== "string" || !source || Buffer.byteLength(source) > MAX_CONTEXT_BYTES
        || typeof r.filetype !== "string" || !/^[a-z]{1,16}$/.test(r.filetype)) throw Error("Invalid display object")
    return "[Lumen · " + r.filetype + "]\n" + visible(source) + "\n\n"
  }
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
  let lastDirectory = "", lastProject = "", projectCheckedAt = 0
  function publish() {
    const state = options.state()
    const directory = canonicalDirectory(state.directory)
    if (directory !== lastDirectory || now() - projectCheckedAt >= 2000) {
      lastDirectory = directory
      lastProject = projectDirectory(directory)
      projectCheckedAt = now()
    }
    const data = { v: 1, id, pid: process.pid, inbox: inboxName, cwd: directory, project: lastProject,
      scope: process.env.LUMEN_EDITOR_SCOPE, title: state.title.slice(0, 160), ready: state.ready }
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
          if (canonicalDirectory(value.cwd) !== canonicalDirectory(current.directory)
            && projectDirectory(value.cwd) !== projectDirectory(current.directory)) throw Error("lcode working directory changed")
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

export type FileReference = { file: string; line: number; column: number; label: string }

export function fileReferences(texts: readonly string[], directory: string): FileReference[] {
  const root = projectDirectory(directory)
  const found = new Map<string, FileReference>()
  for (const source of texts) {
    if (found.size >= 80) break
    const text = source.slice(0, 128 * 1024)
    const candidates = [
      ...Array.from(text.matchAll(/\[[^\]\r\n]*\]\((?:<([^>\r\n]+)>|([^)\r\n]+))\)/g), m => m[1] ?? m[2]),
      ...Array.from(text.matchAll(/\x60([^\x60\r\n]+)\x60/g), m => m[1]),
      ...Array.from(text.matchAll(/(?:^|[\s(\[{"'])([^\s"'()<>\[\]{}\x60]+?(?:#L\d+(?:C\d+)?(?:-L\d+)?|:\d+(?::\d+)?(?:-\d+)?))(?=$|[\s,.;:)\]}"'\x60])/g), m => m[1]),
    ]
    for (const candidate of candidates) {
      if (found.size >= 80) break
      const ref = /^(.*?)(?:#L(\d+)(?:C(\d+))?(?:-L\d+)?|:(\d+)(?::(\d+))?(?:-\d+)?)$/u.exec(candidate.trim())
      if (!ref) continue
      const line = Number(ref[2] ?? ref[4]), column = Number(ref[3] ?? ref[5] ?? 1)
      if (!Number.isSafeInteger(line) || line < 1 || !Number.isSafeInteger(column) || column < 1) continue
      let name = ref[1].trim()
      try { name = decodeURIComponent(name) } catch {}
      if (!name || name.length > 4096 || /[\x00-\x1f\x7f]/u.test(name)
        || /^[a-z][a-z\d+.-]*:\/\//i.test(name) || /^[\\/]{2}/u.test(name)) continue
      for (const base of [directory, root]) {
        try {
          const file = fs.realpathSync.native(path.resolve(base, name))
          const key = canonicalDirectory(file)
          if (!inside(root, key) || !fs.statSync(file).isFile()) continue
          const label = path.relative(root, file).replaceAll("\\", "/") + ":" + line + (column > 1 ? ":" + column : "")
          found.set(JSON.stringify([key, line, column]), { file, line, column, label })
          break
        } catch {}
      }
    }
  }
  return Array.from(found.values())
}

export type NeovimTarget = { id: string; pid: number; cwd: string; file: string; inbox: string }

function readNotice(file: string) {
  const info = fs.lstatSync(file)
  if (!info.isFile() || info.size > 8192) throw Error("Invalid editor notice")
  return JSON.parse(fs.readFileSync(file, "utf8"))
}

export function neovimTargets(directory: string, file: string): NeovimTarget[] {
  const scope = process.env.LUMEN_EDITOR_SCOPE, media = process.env.LUMEN_MEDIA_DIR
  if (!scope || !media) return []
  const root = projectDirectory(directory), canonicalFile = canonicalDirectory(file), parent = path.dirname(media)
  const targets: NeovimTarget[] = []
  let count = 0
  const folders = fs.opendirSync(parent)
  try {
    for (let entry; (entry = folders.readSync());) {
      if (!entry.isDirectory() || !/^lumen-preview-[a-zA-Z0-9]+$/.test(entry.name)) continue
      if (++count > 4096) break
      try {
        const folder = path.join(parent, entry.name)
        const d = readNotice(path.join(folder, "nvim-editor.json"))
        if (d.v !== 1 || d.scope !== scope || d.project !== root || !/^[a-f0-9]{32}$/.test(d.id)
          || d.inbox !== "nvim-editor-" + d.id || typeof d.cwd !== "string"
          || !Number.isSafeInteger(d.pid) || d.pid <= 0) continue
        try { process.kill(d.pid, 0) } catch (e) { if ((e as NodeJS.ErrnoException).code !== "EPERM") continue }
        const inbox = path.join(folder, d.inbox)
        if (!fs.lstatSync(inbox).isDirectory()) continue
        let editing = ""
        try { if (d.file) editing = canonicalDirectory(d.file) } catch {}
        targets.push({ id: d.id, pid: d.pid, cwd: d.cwd, file: editing, inbox })
      } catch {}
    }
  } finally { folders.closeSync() }
  return targets.sort((a,b) => Number(b.file === canonicalFile) - Number(a.file === canonicalFile) || a.pid - b.pid)
}

export async function openInNeovim(target: NeovimTarget, reference: FileReference, directory: string, ticket: string) {
  const media = process.env.LUMEN_MEDIA_DIR
  if (!media || !/^[a-f0-9]{32}$/.test(ticket)) throw Error("Lumen editor bridge is unavailable")
  const request = path.join(target.inbox, ticket + ".json")
  const ackPath = path.join(target.inbox, ticket + ".ack.json")
  const data = { v: 1, target: target.id, id: ticket, createdAt: Date.now(), origin: path.basename(media),
    project: projectDirectory(directory), file: reference.file, line: reference.line, column: reference.column }
  await fs.promises.writeFile(request + ".tmp", JSON.stringify(data), {mode:0o600, flag:"wx"})
  try {
    await fs.promises.rename(request + ".tmp", request)
    for (let i = 0; i < 50; i++) {
      await new Promise(resolve => setTimeout(resolve, 100))
      let ack
      try { ack = readNotice(ackPath) } catch { continue }
      if (ack.ok === true) return
      throw Error(typeof ack.error === "string" ? ack.error : "Neovim could not open the reference")
    }
    throw Error("Neovim did not acknowledge the jump")
  } finally {
    for (const file of [request + ".tmp", request, ackPath]) await fs.promises.rm(file, {force:true}).catch(() => {})
  }
}

export function waitForEditorReturn(ticket: string, restore: () => void) {
  const media = process.env.LUMEN_MEDIA_DIR
  if (!media) return () => {}
  const notice = path.join(media, "lcode-return.json")
  const timer = setInterval(() => {
    try {
      if (readNotice(notice).ticket !== ticket) return
      fs.unlinkSync(notice)
      clearInterval(timer)
      restore()
    } catch {}
  }, 150)
  timer.unref()
  return () => clearInterval(timer)
}
