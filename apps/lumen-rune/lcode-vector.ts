// Rune-only extension of the pinned presentation adapter. OpenTUI still owns
// streaming, focus, scrollback, and the input line. One off-thread layout queue
// shares a Typst font book across blocks. Only measured opaque row IDs enter VT.
import { spawn as spawnLayout } from "node:child_process"
import { randomBytes as nonce } from "node:crypto"
import { unlink as dropLayout } from "node:fs/promises"
import { createInterface as readResponses } from "node:readline"

type Layout = { id:string; ticket:string; width:number; height:number; paths:number }
type RenderNodeContext = Parameters<NonNullable<MarkdownOptions["renderBlock"]>>[1]
type Pending = { ticket:string; finish:(value?: Layout)=>void }
const releaseLayout = (v?: Layout) => {
  if (v && v.id === "asset-0000000000000000V7"+v.ticket+".lmp")
    void dropLayout(join(process.env.LUMEN_MEDIA_DIR!,v.id)).catch(()=>{})
}
function openLayout() {
  const child = spawnLayout(join(process.env.LUMEN_HOME!, "bin", "lumen-preview.exe"), ["--compose"],
    {windowsHide:true, stdio:["pipe","pipe","ignore"]})
  const queue:Pending[]=[]
  let dead=false
  let timer:ReturnType<typeof setTimeout>
  const stop=()=>{
    if (dead) return
    dead=true
    clearTimeout(timer)
    workerLayout=undefined
    child.stdin.end()
    for(const p of queue.splice(0)) p.finish()
  }
  child.once("exit",stop)
  child.once("error",stop)
  child.stdin.on("error",stop)
  readResponses({input:child.stdout}).on("line", line=>{
    const p=queue.shift()
    if(!p) return
    try {
      const obj=JSON.parse(line)
      if(obj.vector && obj.width>0 && obj.height>0 && obj.id==="asset-0000000000000000V7"+p.ticket+".lmp")
        p.finish({...obj,ticket:p.ticket})
      else p.finish()
    }catch{p.finish()}
    if(!queue.length) timer=setTimeout(stop,4000)
  })
  return (request:object)=>new Promise<Layout|undefined>(finish=>{
    if(dead || queue.length>=64) return finish(undefined)
    const ticket=nonce(3).toString("hex")
    const line=JSON.stringify({...request,ticket})
    if(Buffer.byteLength(line)>95000) return finish(undefined)
    clearTimeout(timer)
    queue.push({ticket,finish})
    child.stdin.write(line+"\n")
  })
}
let workerLayout:ReturnType<typeof openLayout>|undefined
function vectorBlock(
  context:RenderContext, block:MarkdownBlock, render:RenderNodeContext, color:()=>ColorInput,
):BoxRenderable|undefined {
  if(!process.env.LUMEN_MEDIA_DIR || !process.env.LUMEN_HOME || process.env.LUMEN_RASTER_ONLY) return
  let item=richBlock(block)
  if(item?.kind==="image" || /\]\(|https?:\/\//i.test(block.raw)) return
  if(block.kind==="heading" || block.kind==="paragraph"){
    const math=/^\s*\$\$([\s\S]+?)\$\$\s*$/.exec(block.raw)
    if(math) item={kind:"math",source:math[1].trim()}
    else if(!item) item={kind:block.kind,source:(block.kind==="heading"?block.raw.replace(/^#{1,6}\s+/,""):block.raw).trim()}
  }
  if(!item || !item.source.trim() || Buffer.byteLength(item.source)>32768) return
  const fallback=render.defaultRender()
  const box=new BoxRenderable(context,{width:"100%",minWidth:0,overflow:"hidden",flexShrink:0,flexDirection:"column"})
  if(fallback) box.add(fallback)
  let pending:ReturnType<typeof setTimeout>|undefined
  let view:TextRenderable|undefined, previous:Layout|undefined, generation=0,dead=false,last=""
  const clear=()=>{
    if(view){box.remove(view);view.destroyRecursively();view=undefined}
    releaseLayout(previous);previous=undefined
    if(fallback) fallback.visible=true
  }
  const update=()=>{
    if(dead || box.width<4) return
    const cols=Math.min(Math.floor(box.width),450)
    const foreground=rgbToHex(parseColor(color())).slice(0,7)
    const request={...item,width:cols*display.cell_width-2,cell_height:display.cell_height,foreground,font:selectedFont}
    const next=JSON.stringify(request)
    if(next===last)return
    last=next
    const epoch=++generation
    if(pending)clearTimeout(pending)
    pending=setTimeout(async()=>{
      const ink=await (workerLayout??=openLayout())(request)
      if(dead || epoch!==generation){releaseLayout(ink);return}
      clear()
      if(!ink) return
      const lines=Math.ceil(ink.height/display.cell_height)
      if(lines>120||ink.width>cols*display.cell_width+1){releaseLayout(ink);return}
      previous=ink
      const content=Array.from({length:lines},(_,y)=>
        Array.from({length:cols},(_,x)=>String.fromCodePoint(0x100000+y*512+x)).join("")).join("\n")
      view=new TextRenderable(context,{width:cols,height:lines,content,wrapMode:"none",fg:"#"+ink.ticket,flexShrink:0})
      if(fallback) fallback.visible=false
      box.add(view)
      box.requestRender()
    },70)
  }
  box.onSizeChange=update
  const unsubscribe=subscribeFont(update)
  context.on("resize",update)
  box.once(RenderableEvents.DESTROYED,()=>{
    dead=true;generation++
    if(pending) clearTimeout(pending)
    context.off("resize",update)
    unsubscribe()
    releaseLayout(previous)
  })
  queueMicrotask(update)
  return box
}
