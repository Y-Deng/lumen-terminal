import { randomUUID } from "node:crypto"
import type { ScrollBoxRenderable } from "@opentui/core"
import { onCleanup } from "solid-js"
import { DialogSelect } from "../ui/dialog-select"
import type { useDialog } from "../ui/dialog"
import { fileReferences, neovimTargets, openInNeovim, waitForEditorReturn, type FileReference, type NeovimTarget } from "./lumen-editor"

type ReplyPart = { text: string; node: () => { y: number; height: number } | undefined }

export function createLumenJump(options: {
  directory: () => string
  scroll: () => ScrollBoxRenderable | undefined
  parts: () => ReplyPart[]
  dialog: ReturnType<typeof useDialog>
  error: (error: unknown) => void
}) {
  let stopWaiting: (() => void) | undefined
  onCleanup(() => stopWaiting?.())

  return () => {
    const scroll = options.scroll()
    if (!scroll || scroll.isDestroyed) return
    const viewport = scroll.viewport
    const visible = options.parts().filter(part => {
      const node = part.node()
      return node && node.y < viewport.y + viewport.height && node.y + node.height > viewport.y
    })
    const directory = options.directory()
    let references: FileReference[]
    try { references = fileReferences(visible.map(p => p.text), directory) }
    catch (error) { options.error(error); return }
    if (references.length === 0) {
      options.error(new Error("No local file:line references in the current reply. Scroll to the reply first."))
      return
    }
    const first = visible[0]
    const priorTop = scroll.scrollTop
    const relativeY = (first?.node()?.y ?? viewport.y) - viewport.y
    const jump = (reference: FileReference, target: NeovimTarget) => {
      options.dialog.clear()
      stopWaiting?.()
      const ticket = randomUUID().replaceAll("-", "")
      const stop = waitForEditorReturn(ticket, () => {
        if (scroll.isDestroyed) return
        const node = first?.node()
        const top = node ? scroll.scrollTop + node.y - scroll.viewport.y - relativeY : priorTop
        scroll.scrollTo(Math.max(0, Math.min(top, scroll.scrollHeight - scroll.viewport.height)))
      })
      stopWaiting = stop
      void openInNeovim(target, reference, directory, ticket).catch(error => {
        stop()
        options.error(error)
      })
    }
    options.dialog.replace(() => (
      <DialogSelect
        title="Jump to Neovim"
        options={references.map(reference => ({ title: reference.label, value: reference }))}
        onSelect={({value: reference}) => {
          let targets: NeovimTarget[]
          try { targets = neovimTargets(directory, reference.file) }
          catch (error) { options.error(error); return }
          if (targets.length === 0) {
            options.error(new Error("Open Neovim in this Lumen window and project first."))
          } else if (targets.length === 1) {
            jump(reference, targets[0])
          } else {
            options.dialog.replace(() => (
              <DialogSelect
                title="Choose a Neovim pane"
                options={targets.map(target => ({ title: target.file || target.cwd, description: "PID " + target.pid, value: target }))}
                onSelect={({value: target}) => jump(reference, target)}
              />
            ))
          }
        }}
      />
    ))
  }
}
