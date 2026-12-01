import { expect, test } from "bun:test"
import fs from "node:fs"
import os from "node:os"
import path from "node:path"
import { canonicalDirectory, createEditorBridge, formatEditorContext, type EditorContext } from "../src/plugin/lumen-editor"

function fixture() {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), "lumen-editor-test-"))
  const project = path.join(root, "project 中文 [x]")
  fs.mkdirSync(project)
  const payload = (target: string): EditorContext => ({
    v: 1, id: "a".repeat(32), target, createdAt: Date.now(), cwd: project,
    file: path.join(project, "sample.tex"), filetype: "tex", modified: true, selection: "character",
    ranges: [{ start: { line: 2, byteColumn: 7, column: 3, offset: 0 }, end: { line: 2, byteColumn: 10, column: 4, offset: 0 }, text: "中文 $x$" }],
  })
  return { root, project, payload, [Symbol.dispose]() { fs.rmSync(root, { recursive: true, force: true }) } }
}
test("context preserves Unicode positions, unsaved snapshot, code fences and visible controls", () => {
  using f = fixture()
  const value = f.payload("target")
  value.ranges[0]!.text = "中文\n```\n\x1b[31m"
  const text = formatEditorContext(value)
  expect(text).toContain("unsaved buffer snapshot")
  expect(text).toContain("L2:C3–L2:C4")
  expect(text).toContain("UTF-8 byte columns 7–10")
  expect(text).toContain("````tex")
  expect(text).toContain("\\x1b[31m")
  expect(text).not.toContain("\x1b")
  expect(text).toContain(JSON.stringify(value.file))
})
test("invalid and oversized context are rejected before any append", () => {
  using f = fixture()
  const value = f.payload("target")
  expect(() => formatEditorContext({ ...value, ranges: [] })).toThrow()
  expect(() => formatEditorContext({ ...value, file: "relative.tex" })).toThrow()
  value.ranges[0]!.text = "a".repeat(65536)
  expect(() => formatEditorContext(value)).toThrow("64 KiB")
})
test("local delivery acknowledges once, rejects wrong directory and busy composer, and cleans up", () => {
  using f = fixture()
  let ready = true, directory = f.project, draft = "Existing question", calls = 0
  const bridge = createEditorBridge({ directory: f.root, state: () => ({ directory, ready, title: "test" }), append: text => { draft += text; calls++; return true } })
  try {
    const value = f.payload(bridge.id)
    const send = (request: EditorContext) => {
      fs.writeFileSync(path.join(bridge.inbox, request.id + ".json"), JSON.stringify(request))
      bridge.tick()
      return JSON.parse(fs.readFileSync(path.join(bridge.inbox, request.id + ".ack.json"), "utf8"))
    }
    expect(send(value).ok).toBe(true)
    expect(draft).toStartWith("Existing question")
    expect(draft).toContain("中文 $x$")
    expect(send(value).ok).toBe(true)
    expect(calls).toBe(1)
    ready = false
    expect(send({ ...value, id: "b".repeat(32) }).ok).toBe(false)
    ready = true; directory = f.root
    expect(send({ ...value, id: "c".repeat(32) }).ok).toBe(false)
    expect(send({ ...value, id: "d".repeat(32), target: "other" }).ok).toBe(false)
    expect(send({ ...value, id: "e".repeat(32), createdAt: 0 }).ok).toBe(false)
    expect(calls).toBe(1)
    const info = JSON.parse(fs.readFileSync(bridge.descriptor, "utf8"))
    expect(info.cwd).toBe(canonicalDirectory(f.root))
  } finally { bridge.dispose() }
  expect(fs.existsSync(bridge.descriptor)).toBe(false)
  expect(fs.existsSync(bridge.inbox)).toBe(false)
})
test("each pane has its own inbox and disposing one cannot erase another target", () => {
  using f = fixture()
  const options = { directory: f.root, state: () => ({ directory: f.project, title: "pane", ready: true }), append: () => true }
  const a = createEditorBridge(options), b = createEditorBridge(options)
  a.dispose()
  expect(JSON.parse(fs.readFileSync(b.descriptor, "utf8")).id).toBe(b.id)
  expect(fs.existsSync(b.inbox)).toBe(true)
  b.dispose()
})
