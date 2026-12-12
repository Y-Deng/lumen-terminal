// Applied to the pinned OpenCode TUI, never to its model/session engine.
import { execFile } from "node:child_process"
import { readFile } from "node:fs/promises"
import { watchFile, unwatchFile } from "node:fs"
import { join } from "node:path"
import display from "./lumen-display.json"
import {bindObject, inlineParagraph, inlineContainer} from "./lumen-inline"
import {
  BoxRenderable, ImageRenderable, NativeImage, RenderableEvents, TextRenderable,
  parseColor, rgbToHex, type ColorInput, type MarkdownBlock, type MarkdownOptions,
  type RenderContext,
} from "@opentui/core"

export const enabled = !!process.env.LUMEN_RICH_RENDERER && process.env.TERM_PROGRAM === "LumenIced"
// One subscription per process, not one file poll per reply block. Old replies
// must invalidate their raster cache even when the terminal size is unchanged.
let selectedFont: string | undefined
const fontListeners = new Set<() => void>()
const fontPath = () => join(process.env.LUMEN_MEDIA_DIR!, "display-font.json")
async function refreshFont() {
  const next = await readFile(fontPath(), "utf8")
    .then(text => { try { return JSON.parse(text).font || undefined } catch { return selectedFont } }, () => selectedFont)
  if (next === selectedFont) return
  selectedFont = next
  for (const listener of fontListeners) listener()
}
function subscribeFont(listener: () => void) {
  if (!fontListeners.size) {
    watchFile(fontPath(), { interval: 250, persistent: false }, refreshFont)
    void refreshFont()
  }
  fontListeners.add(listener)
  return () => {
    fontListeners.delete(listener)
    if (!fontListeners.size) unwatchFile(fontPath(), refreshFont)
  }
}
type Rich = { kind: "paragraph" | "heading" | "math" | "table" | "image"; source: string }
export function richBlock(block: MarkdownBlock): Rich | undefined {
  if (block.kind === "table") return { kind: "table", source: block.raw }
  if (block.kind === "code" && /^(math|latex|tex)$/.test(block.lang ?? "") && block.closed)
    return { kind: "math", source: block.text }
  if (block.kind !== "paragraph" && block.kind !== "heading") return
  const display = /^\s*\\\[([\s\S]+?)\\\]\s*$/.exec(block.raw)
  if (display) return { kind: "math", source: display[1].trim() }
  const image = /^\s*!\[[^\]]*\]\((?:<([^>]+)>|([^\s)]+))(?:\s+"[^"]*")?\)\s*$/.exec(block.raw)
  if (image) return { kind: "image", source: image[1] ?? image[2] }
  // The upstream parser still owns fences, lists, quotes, links and all normal prose.
  if (/(?:\$[^$\n]+\$|\\\([\s\S]+?\\\))/.test(block.raw))
    return { kind: block.kind, source: block.kind === "heading" ? block.raw.replace(/^\s*#{1,6}\s+/, "").trim() : block.raw }
}

// Bounded, deduplicated asynchronous work; a stream never spawns one process per frame.
const cache = new Map<string, Promise<Uint8Array>>()
const sizes = new Map<string, number>()
let cachedBytes = 0
function evict(key: string) {
  cachedBytes -= sizes.get(key) ?? 0
  sizes.delete(key)
  cache.delete(key)
}
let running = 0
const queue: (() => void)[] = []
function limited<T>(run: () => Promise<T>): Promise<T> {
  return new Promise((resolve, reject) => {
    const start = () => {
      running++
      run().then(resolve, reject).finally(() => { running--; queue.shift()?.() })
    }
    if (running < 2) start()
    else if (queue.length < 64) queue.push(start)
    else reject(new Error("Too many pending rich blocks"))
  })
}

function raster(request: object): Promise<Uint8Array> {
  const key = JSON.stringify(request)
  const prior = cache.get(key)
  if (prior) return prior
  const task = limited(() => new Promise<Uint8Array>((resolve, reject) => {
    const child = execFile(process.env.LUMEN_RICH_RENDERER!, [], {
      windowsHide: true, timeout: 20_000, maxBuffer: 16 * 1024 * 1024, encoding: "buffer",
    }, (error, stdout, stderr) => {
      if (error) reject(new Error(stderr.toString().trim().slice(0, 240) || "Rich rendering failed"))
      else resolve(new Uint8Array(stdout))
    })
    child.stdin?.on("error", () => {})
    child.stdin?.end(key)
  }))
  cache.set(key, task)
  task.then(bytes => {
    if (cache.get(key) !== task) return
    sizes.set(key, bytes.length)
    cachedBytes += bytes.length
    while (cachedBytes > 64 * 1024 * 1024) evict(cache.keys().next().value!)
  }, () => {})
  // Do not keep an unbounded history of source documents or textures in RAM.
  if (cache.size > 48) evict(cache.keys().next().value!)
  return task
}

async function imageBytes(source: string): Promise<Uint8Array> {
  if (/^https?:\/\//i.test(source)) {
    const response = await fetch(source, { signal: AbortSignal.timeout(20_000) })
    if (!response.ok || !response.body) throw new Error(`Image HTTP ${response.status}`)
    const reader = response.body.getReader()
    const chunks: Uint8Array[] = []
    let size = 0
    try {
      for (;;) {
        const part = await reader.read()
        if (part.done) break
        size += part.value.length
        if (size > 16 * 1024 * 1024) throw new Error("Image exceeds 16 MiB")
        chunks.push(part.value)
      }
    } finally { await reader.cancel() }
    const result = new Uint8Array(size)
    let offset = 0
    for (const chunk of chunks) { result.set(chunk, offset); offset += chunk.length }
    return result
  }
  if (/^data:image\/(png|jpeg|webp|gif);base64,/i.test(source)) {
    if (source.length > 22 * 1024 * 1024) throw new Error("Image exceeds 16 MiB")
    return Buffer.from(source.slice(source.indexOf(",") + 1), "base64")
  }
  if (/^[a-z][a-z\d+.-]*:/i.test(source) && !/^[a-z]:[\\/]/i.test(source)) throw new Error("Unsupported image URI")
  const { stat } = await import("node:fs/promises")
  if ((await stat(source)).size > 16 * 1024 * 1024) throw new Error("Image exceeds 16 MiB")
  return readFile(source)
}

export function createLumenMarkdownRenderer(
  context: RenderContext,
  color: () => ColorInput,
  plugins: () => MarkdownOptions["renderBlock"],
  background: () => ColorInput = () => "#14181b",
): NonNullable<MarkdownOptions["renderBlock"]> {
  const renderer: NonNullable<MarkdownOptions["renderBlock"]> = (block, render) => {
    if (enabled && render.conceal && (block.kind === "list" || block.kind === "quote") && /(?:\$[^$\n]+\$|\\\([\s\S]+?\\\))/.test(block.raw))
      return inlineContainer(context, block, render, color, renderer)
    const rich = enabled && render.conceal ? richBlock(block) : undefined
    if (!rich) return plugins()?.(block, render)
    if (rich.kind === "paragraph" || rich.kind === "heading")
      return inlineParagraph(context, block, render, () => ({foreground:rgbToHex(parseColor(color())).slice(0,7),background:rgbToHex(parseColor(background())).slice(0,7),font:selectedFont}), raster, subscribeFont) ?? plugins()?.(block, render)
    const fallback = render.defaultRender()
    const box = new BoxRenderable(context, { width: "100%", minWidth: 0, overflow: "hidden", flexDirection: "column", flexShrink: 0 })
    if (fallback) box.add(fallback)
    let picture: ImageRenderable | undefined
    let native: NativeImage | undefined
    let error: TextRenderable | undefined
    let timer: ReturnType<typeof setTimeout> | undefined
    let generation = 0
    let last = ""
    let dead = false
    const update = () => {
      if (dead || box.width < 3) return
      // Lumen's logical grid is 9x20. Its pixel-size reply advertises a 3x
      // backing surface for lcode so OpenTUI retains supersampled image pixels.
      // Using that physical size for layout would also triple the text's size.
      const cellWidth = display.cell_width
      const cellHeight = display.cell_height
      const foreground = rgbToHex(parseColor(color())).slice(0, 7)
      const fill = rgbToHex(parseColor(background())).slice(0, 7)
      const font = selectedFont
      const key = `${box.width}:${cellWidth}:${cellHeight}:${foreground}:${fill}:${font}`
      if (key === last) return
      last = key
      const current = ++generation
      if (timer) clearTimeout(timer)
      timer = setTimeout(async () => {
        try {
          if (dead || current !== generation) return
          const bytes = rich.kind === "image" ? await imageBytes(rich.source) : await raster({
            ...rich, width: Math.round(box.width * cellWidth), cell_height: cellHeight, pixel_ratio: display.rich_pixel_ratio, foreground, background: fill, font,
          })
          if (dead || current !== generation) return
          const loaded = NativeImage.decode(bytes)
          const info = loaded.info()
          const scale = Math.min(1, box.width * cellWidth / info.width)
          const rows = Math.max(1, Math.ceil(info.height * scale / cellHeight))
          if (rows > 1200) { loaded.dispose(); throw new Error("Rich block exceeds 1200 rows") }
          if (picture) { box.remove(picture); picture.destroyRecursively() }
          native?.dispose()
          native = loaded
          picture = new ImageRenderable(context, {
            source: loaded, width: Math.max(1, Math.min(box.width, Math.ceil(info.width * scale / cellWidth))),
            height: rows, flexShrink: 0, protocol: "kitty", fit: "fit",
          })
          if (rich.kind === "image" || rich.kind === "table" || rich.kind === "math") {
            bindObject(picture, loaded, {kind: rich.kind, source: rich.source})
          }
          if (fallback) fallback.visible = false
          if (error) error.visible = false
          box.add(picture)
          box.requestRender()
        } catch (cause) {
          if (dead || current !== generation) return
          if (fallback) fallback.visible = true
          if (picture) { box.remove(picture); picture.destroyRecursively(); picture = undefined }
          native?.dispose(); native = undefined
          if (!error) { error = new TextRenderable(context, { width: "100%", fg: "#e0a050", content: "" }); box.add(error) }
          error.content = `[Lumen: ${String(cause instanceof Error ? cause.message : cause).slice(0, 240)}]`
          error.visible = true
          box.requestRender()
        }
      }, 120)
    }
    box.onSizeChange = update
    const unsubscribe = subscribeFont(update)
    context.on("resize", update)
    box.once(RenderableEvents.DESTROYED, () => {
      dead = true; generation++
      if (timer) clearTimeout(timer)
      context.off("resize", update)
      unsubscribe()
      native?.dispose()
    })
    queueMicrotask(update)
    return box
  }
  return renderer
}
