// Real TypeScript adapter and actual Neovim. No model, credentials or TUI.
import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import fs from "node:fs"
import path from "node:path"
import { setTimeout as delay } from "node:timers/promises"
import {
  createEditorBridge, fileReferences, neovimTargets, openInNeovim, waitForEditorReturn,
} from "../../integrations/opencode/lumen-editor.ts"

const nvim = process.argv[2], media = process.env.LUMEN_MEDIA_DIR, directory = process.cwd()
const draft = []
const bridge = createEditorBridge({
  directory: media,
  state: () => ({directory, ready:true, title:"Local test"}),
  append(text) { draft.push(text); return true },
})
async function until(read) {
  for (let i = 0; i < 100; i++) {
    bridge.tick()
    const value = read()
    if (value) return value
    await delay(25)
  }
  throw Error("Timed out waiting for the editor")
}
const trigger = name => fs.writeFileSync(path.join(nvim, name), "")
const message = name => until(() => {
  try { return JSON.parse(fs.readFileSync(path.join(nvim, name + ".json"), "utf8")) }
  catch { return null }
})
let stop
try {
  trigger("lcode")
  const text = await until(() => draft[0])
  assert.match(text, /unsaved buffer snapshot/)
  assert.match(text, /2, 4, 6, 8/)
  assert.equal(draft.length, 1)
  const [reference] = fileReferences(["src/other.tex:2:3"], directory)
  const [target] = neovimTargets(directory, reference.file)
  const ticket = randomUUID().replaceAll("-", "")
  let restored = false
  stop = waitForEditorReturn(ticket, () => { restored = true })
  await openInNeovim(target, reference, directory, ticket)
  const info = await message("jumped")
  assert.equal(info.origin, path.basename(media))
  assert.equal(info.ticket, ticket)
  assert.deepEqual(info.cursor, [2, 6])
  trigger("back")
  assert.equal((await message("return")).event, "return")
  // Stand in for the window manager only. The Rune probe covers focus itself.
  fs.writeFileSync(path.join(media, "lcode-return.json"), JSON.stringify({ticket}))
  await until(() => restored)
} finally {
  stop?.()
  bridge.dispose()
}
