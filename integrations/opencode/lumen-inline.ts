// Keep prose in the same terminal glyph renderer as ordinary Markdown/Neovim.
// Only measured math ink uses Kitty images. Whole rows belong to OpenTUI layout.
import {
  BoxRenderable, ImageRenderable, MarkdownRenderable, NativeImage, RenderableEvents,
  StyledText, TextBuffer, TextBufferView, TextRenderable, parseColor,
  type ColorInput, type MarkdownBlock, type MarkdownInlineSpan, type MarkdownOptions, type RenderContext,
  type RenderNodeContext, type TextChunk,
} from "@opentui/core"
import display from "./lumen-display.json"
import { crc32 } from "node:zlib"
import { join } from "node:path"
import { renameSync, writeFileSync } from "node:fs"

// OpenTUI owns the Kitty ids. Match the exact transmitted RGBA raster, including
// padding, without inferring source from text or stale screen coordinates.
type ObjectSource = { kind: "math" | "table" | "image"; source: string }
const published = new Map<ImageRenderable, { key: string; value: ObjectSource }>()
let pendingPublish = false
function publishObjects() {
  if (pendingPublish) return
  pendingPublish = true
  queueMicrotask(() => {
    pendingPublish = false
    const root = process.env.LUMEN_MEDIA_DIR
    if (!root) return
    const objects = new Map<string, ObjectSource | null>()
    let bytes = 0
    for (const { key, value } of published.values()) {
      const prior = objects.get(key)
      if (prior !== undefined) {
        if (prior?.source !== value.source || prior.kind !== value.kind) objects.set(key, null)
        continue
      }
      bytes += Buffer.byteLength(JSON.stringify(value))
      if (bytes > 1024 * 1024 || objects.size >= 512) continue
      objects.set(key, value)
    }
    const file = join(root, "display-objects.json")
    try {
      writeFileSync(file + ".tmp", JSON.stringify(Object.fromEntries(objects)), { mode: 0o600 })
      renameSync(file + ".tmp", file)
    } catch { /* A closing pane may already have released its private directory. */ }
  })
}
export function bindObject(picture: ImageRenderable, image: NativeImage, value: ObjectSource) {
  if (!process.env.LUMEN_MEDIA_DIR || Buffer.byteLength(value.source) > 65536 || value.source.startsWith("data:")) return
  const raw = image.raw("rgba8")
  const key = [raw.width, raw.height, crc32(raw.data)].join("-")
  published.set(picture, { key, value })
  picture.once(RenderableEvents.DESTROYED, () => {
    published.delete(picture)
    publishObjects()
  })
  publishObjects()
}

export type InlineInk = {png: string; width: number; height: number; baseline: number; density: number}
type Piece = {text: string; span: MarkdownInlineSpan; columns: number; ink?: InlineInk; scale?: number}
type Line = {pieces: Piece[]; columns: number; above: number; rows: number; baseline: number}
const words = new Intl.Segmenter(undefined, {granularity: "word"})
const graphemes = new Intl.Segmenter(undefined, {granularity: "grapheme"})

export function layoutInline(spans: MarkdownInlineSpan[], inks: Map<string, InlineInk>, columns: number, measure: (s: string) => number): Line[] {
  const lines: Line[] = []
  let pieces: Piece[] = [], used = 0
  const flush = () => {
    const ascent = Math.max(display.text_baseline, ...pieces.map(p => p.ink ? p.ink.baseline * p.scale! : 0))
    const above = Math.max(0, Math.ceil((ascent - display.text_baseline) / display.cell_height))
    const baseline = above * display.cell_height + display.text_baseline
    const descent = Math.max(display.cell_height - display.text_baseline, ...pieces.map(p => p.ink ? (p.ink.height - p.ink.baseline) * p.scale! + 1 : 0))
    lines.push({pieces, columns: used, above, baseline, rows: Math.max(1, Math.ceil((baseline + descent) / display.cell_height))})
    pieces = []; used = 0
  }
  const put = (p: Piece) => {
    if (used && used + p.columns > columns) flush()
    if (!used && !p.ink && /^\s+$/.test(p.text)) return
    pieces.push(p); used += p.columns
  }
  for (const span of spans) {
    const ink = span.math === undefined ? undefined : inks.get(span.math)
    if (ink) {
      const scale = Math.min(1, Math.max(1, columns * display.cell_width - 2) / ink.width)
      put({span, ink, scale, text: "", columns: Math.min(columns, Math.max(1, Math.ceil((ink.width * scale + 2) / display.cell_width)))})
      continue
    }
    const text = span.math === undefined ? span.text : `$${span.math}$`
    for (const word of words.segment(text)) {
      if (word.segment.includes("\n")) {
        for (const ch of word.segment) if (ch === "\n") flush(); else put({text: ch, span, columns: measure(ch)})
        continue
      }
      const width = measure(word.segment)
      if (width <= columns && !/\p{Script=Han}/u.test(word.segment)) put({text: word.segment, span, columns: width})
      else for (const g of graphemes.segment(word.segment)) put({text: g.segment, span, columns: measure(g.segment)})
    }
  }
  if (pieces.length || !lines.length) flush()
  return lines
}

export function inlineParagraph(
  context: RenderContext, block: MarkdownBlock, render: RenderNodeContext,
  settings: () => {foreground: string; background: string; font?: string},
  raster: (request: object) => Promise<Uint8Array>, subscribe: (listener: () => void) => () => void,
): BoxRenderable | undefined {
  let spans: MarkdownInlineSpan[] = []
  // Use the upstream parser for emphasis, links, escapes and code-vs-math spans.
  const parser = new MarkdownRenderable(context, {
    content: block.raw, syntaxStyle: render.syntaxStyle, extensions: ["math"], conceal: true,
    inlineHook: parsed => { spans = parsed; return parsed },
  })
  parser.destroyRecursively()
  if (!spans.some(s => s.math !== undefined)) return
  const fallback = render.defaultRender()
  const box = new BoxRenderable(context, {width: "100%", minWidth: 0, flexDirection: "column", flexShrink: 0})
  if (fallback) box.add(fallback)
  let dead = false, generation = 0, last = ""
  let timer: ReturnType<typeof setTimeout> | undefined
  const update = () => {
    if (dead || box.width < 3) return
    const colors = settings()
    const columns = Math.floor(box.width)
    const key = JSON.stringify([columns, colors, context.widthMethod])
    if (key === last) return
    last = key
    const current = ++generation
    if (timer) clearTimeout(timer)
    timer = setTimeout(async () => {
      const inks = new Map<string, InlineInk>()
      const errors: string[] = []
      await Promise.all([...new Set(spans.flatMap(s => s.math === undefined ? [] : [s.math]))].map(async source => {
        try {
          const bytes = await raster({kind: "inline", source, width: columns * display.cell_width, cell_height: display.cell_height, pixel_ratio: display.rich_pixel_ratio, ...colors})
          const ink: InlineInk = JSON.parse(Buffer.from(bytes).toString("utf8"))
          if (![ink.width, ink.height, ink.density].every(n => Number.isFinite(n) && n > 0) || !Number.isFinite(ink.baseline) || typeof ink.png !== "string") throw Error("Invalid inline math metrics")
          inks.set(source, ink)
        } catch (cause) { errors.push(String(cause instanceof Error ? cause.message : cause).slice(0, 240)) }
      }))
      if (dead || current !== generation) return
      const text = TextBuffer.create(context.widthMethod, context.nativeScene)
      const view = TextBufferView.create(text)
      const widths = new Map<string, number>()
      const measure = (s: string) => {
        const old = widths.get(s)
        if (old !== undefined) return old
        text.setText(s)
        const width = view.measureForDimensions(100000, 1)?.widthColsMax ?? [...s].length
        widths.set(s, width)
        return width
      }
      let lines: Line[]
      try { lines = layoutInline(spans, inks, columns, measure) }
      finally { view.destroy(); text.destroy() }
      for (const child of box.getChildren()) if (child !== fallback) { box.remove(child); child.destroyRecursively() }
      if (fallback) fallback.visible = false
      try {
        for (const line of lines) {
          const row = new BoxRenderable(context, {width: "100%", height: line.rows, flexShrink: 0, overflow: "hidden"})
          const chunks: TextChunk[] = line.pieces.map(p => ({__isChunk: true, text: p.ink ? " ".repeat(p.columns) : p.text, fg: p.span.fg, bg: p.span.bg, attributes: p.span.attributes, link: p.span.link}))
          row.add(new TextRenderable(context, {content: new StyledText(chunks), fg: colors.foreground, width: columns, height: 1, top: line.above, position: "absolute", wrapMode: "none", flexShrink: 0}))
          let left = 0
          for (const piece of line.pieces) {
            if (piece.ink) {
              const ink = piece.ink
              let image = NativeImage.decode(Buffer.from(ink.png, "base64"))
              if (piece.scale! < 1) {
                const resized = image.resize({width: Math.max(1, Math.round(image.width * piece.scale!)), height: Math.max(1, Math.round(image.height * piece.scale!)), kernel: "catmull-rom"})
                image.dispose(); image = resized
              }
              const top = Math.max(0, Math.round((line.baseline - ink.baseline * piece.scale!) * ink.density))
              const inset = Math.round(ink.density)
              const bg = parseColor(colors.background)
              const padded = image.extend({top, left: inset, right: Math.max(0, Math.round(piece.columns * display.cell_width * ink.density) - image.width - inset), bottom: Math.max(0, Math.round(line.rows * display.cell_height * ink.density) - image.height - top), background: [Math.round(bg.r * 255), Math.round(bg.g * 255), Math.round(bg.b * 255), 255]})
              image.dispose()
              const picture = new ImageRenderable(context, {source: padded, width: piece.columns, height: line.rows, left, top: 0, position: "absolute", flexShrink: 0, fit: "fill", protocol: "kitty"})
              bindObject(picture, padded, {kind: "math", source: piece.span.math!})
              picture.once(RenderableEvents.DESTROYED, () => padded.dispose())
              row.add(picture)
            }
            left += piece.columns
          }
          box.add(row)
        }
        if (errors.length) box.add(new TextRenderable(context, {content: `[Lumen: ${[...new Set(errors)].join("; ")}]`, fg: "#e0a050", width: "100%"}))
      } catch (cause) {
        for (const child of box.getChildren()) if (child !== fallback) { box.remove(child); child.destroyRecursively() }
        if (fallback) fallback.visible = true
        box.add(new TextRenderable(context, {content: `[Lumen: ${String(cause).slice(0,240)}]`, fg: "#e0a050", width: "100%"}))
      }
      box.requestRender()
    }, 80)
  }
  box.onSizeChange = update
  context.on("resize", update)
  const unsubscribe = subscribe(update)
  box.once(RenderableEvents.DESTROYED, () => {dead = true; generation++; if (timer) clearTimeout(timer); context.off("resize", update); unsubscribe()})
  queueMicrotask(update)
  return box
}

/** Native list/quote containers, used only when a descendant has inline math.
 * Each leaf remains a real Markdown parser, rather than flattening list source. */
export function inlineContainer(context: RenderContext, block: MarkdownBlock, render: RenderNodeContext, color: () => ColorInput, renderBlock: NonNullable<MarkdownOptions["renderBlock"]>): BoxRenderable {
  const leaf = (b: MarkdownBlock) => {
    if (b.kind === "list" || b.kind === "quote") return inlineContainer(context,b,render,color,renderBlock)
    return new MarkdownRenderable(context, {content:b.raw,syntaxStyle:render.syntaxStyle,extensions:["math"],conceal:true,width:"100%",minWidth:0,flexShrink:0,fg:color(),renderBlock})
  }
  const box = new BoxRenderable(context, {width:"100%",minWidth:0,flexShrink:0,flexDirection:"column"})
  if (block.kind === "quote") {
    box.border = ["left"]; box.borderColor = color(); box.paddingLeft = 1
    for (const child of block.children) box.add(leaf(child))
    return box
  }
  const markerWidth = block.ordered ? String((block.start ?? 1) + block.children.length - 1).length + 2 : 2
  for (const [i,item] of block.children.entries()) {
    const row = new BoxRenderable(context, {width:"100%",flexShrink:0,flexDirection:"row"})
    const marker = item.checked === undefined ? block.ordered ? `${(block.start ?? 1)+i}.` : "-" : item.checked ? "☑" : "☐"
    row.add(new TextRenderable(context, {content:marker,width:markerWidth,height:1,fg:color(),flexShrink:0}))
    const body = new BoxRenderable(context, {flexGrow:1,flexBasis:0,minWidth:0,flexDirection:"column",flexShrink:0})
    for (const child of item.children) body.add(leaf(child))
    row.add(body); box.add(row)
  }
  return box
}
