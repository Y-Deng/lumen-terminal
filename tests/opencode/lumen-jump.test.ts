import { expect, test } from "bun:test"
import fs from "node:fs"
import os from "node:os"
import path from "node:path"
import { canonicalDirectory, createEditorBridge, fileReferences, projectDirectory, type EditorContext } from "../src/plugin/lumen-editor"

function fixture() {
  const temp = fs.mkdtempSync(path.join(os.tmpdir(), "lumen-jump-"))
  const root = path.join(temp, "project 中文")
  const source = path.join(root, "sections")
  const chat = path.join(root, "chat")
  fs.mkdirSync(source, {recursive:true})
  fs.mkdirSync(chat)
  fs.writeFileSync(path.join(root, ".git"), "gitdir: another directory")
  fs.mkdirSync(path.join(chat, ".opencode"))
  const file = path.join(source, "结果 [图].tex")
  fs.writeFileSync(file, "test")
  fs.writeFileSync(path.join(source, "compact.tex"), "test")
  fs.writeFileSync(path.join(temp, "outside.tex"), "test")
  return { temp, root, source, chat, file, [Symbol.dispose]() { fs.rmSync(temp, {recursive:true,force:true}) } }
}

test("resolves reply references from subdirectories without following external paths", () => {
  using f = fixture()
  const tick = String.fromCharCode(96)
  const found = fileReferences([
    "请看 " + tick + "sections/结果 [图].tex:87:2" + tick + " 和 sections/compact.tex:12-16.",
    "[图](<../sections/结果 [图].tex#L91-L94>) " + tick + f.file + ":87:2" + tick,
    "[remote](https://example.invalid/a.tex#L2) " + tick + "../../outside.tex:4" + tick,
  ], f.chat)
  expect(projectDirectory(f.chat)).toBe(canonicalDirectory(f.root))
  expect(found.map(r => r.label).sort()).toEqual([
    "sections/compact.tex:12", "sections/结果 [图].tex:87:2", "sections/结果 [图].tex:91",
  ].sort())
})

test("editor draft delivery accepts sibling working directories under a common project", () => {
  using f = fixture()
  let calls = 0
  const bridge = createEditorBridge({directory:f.temp,state:() => ({directory:f.chat,ready:true,title:"test"}),append:() => { calls++;return true }})
  try {
    const position = {line:1,column:1,byteColumn:1,offset:0}
    const request: EditorContext = {v:1,id:"a".repeat(32),target:bridge.id,createdAt:Date.now(),cwd:f.source,file:f.file,filetype:"tex",
      modified:true,selection:"line",ranges:[{start:position,end:position,text:"unsaved"}]}
    fs.writeFileSync(path.join(bridge.inbox, request.id + ".json"), JSON.stringify(request))
    bridge.tick()
    expect(calls).toBe(1)
    expect(JSON.parse(fs.readFileSync(path.join(bridge.inbox,request.id + ".ack.json"),"utf8")).ok).toBe(true)
  } finally { bridge.dispose() }
})
