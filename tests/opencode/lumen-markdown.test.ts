import {expect, test} from "bun:test"
import {execFileSync} from "node:child_process"
import {readFile,writeFile} from "node:fs/promises"
import {join} from "node:path"
import {MarkdownRenderable, ImageRenderable, TextRenderable, SyntaxStyle, type BaseRenderable, type MarkdownBlock} from "@opentui/core"
import {createTestRenderer} from "@opentui/core/testing"
import {createLumenMarkdownRenderer, richBlock} from "../src/plugin/lumen-markdown"

function pictures(node: BaseRenderable): ImageRenderable[] {
  return [...(node instanceof ImageRenderable ? [node] : []), ...node.getChildren().flatMap(pictures)]
}
function nativeText(node: BaseRenderable): string {
  if (!node.visible) return ""
  return (node instanceof TextRenderable ? node.plainText : "") + node.getChildren().map(nativeText).join("")
}

for (const width of [100,38]) test(`inline prose remains native, tall math reserves full rows, and long tails wrap at ${width}`,async()=>{
  const output=await createTestRenderer({width,height:100,remote:true})
  const source="中文正文和 English words 保持字体。 ".repeat(12)+"高公式 $\\frac{\\sum_{i=1}^{n}a_i}{\\int_0^1 f(x)dx}$ 后面还有内容 INLINE_END_MARKER"
  const markdown=new MarkdownRenderable(output.renderer,{syntaxStyle:SyntaxStyle.fromStyles({default:{fg:"#ffffff"}},output.renderer.nativeScene),content:source,extensions:["math"],conceal:true,width:"100%",renderBlock:createLumenMarkdownRenderer(output.renderer,()=>"#ffffff",()=>undefined)})
  output.renderer.root.add(markdown)
  try {
    output.renderer.start()
    await output.waitForFrame(()=>pictures(markdown).length===1 && nativeText(markdown).includes("INLINE_END_MARKER"),{maxPasses:600})
    expect(nativeText(markdown)).toContain("English words")
    expect(nativeText(markdown)).toContain("中文正文")
    const first=pictures(markdown)[0]
    expect(first.height).toBeGreaterThan(1)
    expect(first.width).toBeLessThan(width)
    expect(first.image!.width).toBe(first.width*9*3)
    expect(first.image!.height).toBe(first.height*20*3)
    expect(output.captureCharFrame()).toContain("INLINE_END_MARKER")
    output.resize(Math.floor(width/2),100)
    await output.waitForFrame(()=>pictures(markdown).length===1 && pictures(markdown)[0]!==first,{maxPasses:600})
    expect(nativeText(markdown)).toContain("INLINE_END_MARKER")
    expect(pictures(markdown)[0].x+pictures(markdown)[0].width).toBeLessThanOrEqual(Math.floor(width/2))
  } finally {output.renderer.destroy()}
},30000)

test("native list and quote prose keeps math inline; one bad formula does not erase the paragraph",async()=>{
  const output=await createTestRenderer({width:60,height:70,remote:true})
  const markdown=new MarkdownRenderable(output.renderer,{syntaxStyle:SyntaxStyle.fromStyles({default:{fg:"#ffffff"}},output.renderer.nativeScene),content:"- 列表正文 $x^2$ 列表结束\n  - 嵌套 $\\frac{a}{b}$ 结束\n\n> 引用 $y$ 引用结束\n\n错误 $\\input{secret}$ 正常 $z^2$ KEEP_TAIL",extensions:["math"],conceal:true,width:"100%",renderBlock:createLumenMarkdownRenderer(output.renderer,()=>"#ffffff",()=>undefined)})
  output.renderer.root.add(markdown)
  try {
    output.renderer.start()
    await output.waitForFrame(()=>pictures(markdown).length===4 && nativeText(markdown).includes("[Lumen:"),{maxPasses:600})
    for(const text of ["列表正文","列表结束","嵌套","引用结束","KEEP_TAIL","secret"])expect(nativeText(markdown)).toContain(text)
    expect(pictures(markdown).every(p=>p.width<20)).toBe(true)
  } finally {output.renderer.destroy()}
},30000)
test("classifies only rich content, preserving ordinary text and fenced source", () => {
  const block=(kind: MarkdownBlock["kind"],text:string):MarkdownBlock=>({index:0,kind,text,raw:text,children:[]})
  expect(richBlock(block("paragraph","plain text"))).toBeUndefined()
  expect(richBlock(block("code","$not math$"))).toBeUndefined()
  expect(richBlock(block("paragraph","inline $x^2$ text"))?.kind).toBe("paragraph")
  expect(richBlock(block("heading","Title $x$"))?.kind).toBe("heading")
  expect(richBlock(block("paragraph",String.raw`\[\operatorname{sgn}(x)\]`))).toEqual({kind:"math",source:String.raw`\operatorname{sgn}(x)`})
  expect(richBlock(block("paragraph","![photo](<a b.png>)"))).toEqual({kind:"image",source:"a b.png"})
})

for (const width of [100,44]) test(`real Markdown tree renders native rich blocks and reflows at ${width} columns`,async()=>{
  const output=await createTestRenderer({width,height:40,remote:true,kittyKeyboard:true})
  const markdown=new MarkdownRenderable(output.renderer,{
    syntaxStyle:SyntaxStyle.fromStyles({default:{fg:"#ffffff"}},output.renderer.nativeScene),
    content:"Before.\n\nInline $\\frac{a}{b}$ text.\n\n$$\n\\int_0^1 x dx\n$$\n\n| A | B |\n| --- | --- |\n| 中文 | $x^2$ |\n\nAfter.",
    extensions:["math"],conceal:true,streaming:false,width:"100%",
    renderBlock:createLumenMarkdownRenderer(output.renderer,()=>"#ffffff",()=>undefined),
  })
  output.renderer.root.add(markdown)
  try {
    output.renderer.start()
    await output.waitForFrame(()=>pictures(markdown).length===3,{maxPasses:600})
    const initial=pictures(markdown)
    expect(initial.every(p=>p.image && p.height>0)).toBe(true)
    expect(initial.every(p=>p.image!.width>=p.width*9*2.9)).toBe(true)
    expect(initial[0].y).toBeLessThan(initial[1].y)
    expect(initial[1].y).toBeLessThan(initial[2].y)
    output.resize(Math.floor(width/2),40)
    await output.waitForFrame(()=>pictures(markdown).length===3 && pictures(markdown).every(p=>!initial.includes(p)),{maxPasses:600})
    expect(pictures(markdown).every(p=>p.width<=Math.floor(width/2))).toBe(true)
    markdown.destroyRecursively()
    await output.renderOnce()
    expect(pictures(output.renderer.root)).toHaveLength(0)
  } finally {output.renderer.destroy()}
},30000)

test("Chinese prose stays native while the table refreshes after a font change without resizing",async()=>{
  const file=join(process.env.LUMEN_MEDIA_DIR!,"display-font.json")
  const saved=await readFile(file,"utf8").catch(()=>'{"font":""}')
  const output=await createTestRenderer({width:100,height:40,remote:true})
  await writeFile(file,JSON.stringify({font:"SimSun"}))
  const markdown=new MarkdownRenderable(output.renderer,{
    syntaxStyle:SyntaxStyle.fromStyles({default:{fg:"#ffffff"}},output.renderer.nativeScene),
    content:"# 中文标题 $x$\n\n中文字体测试 $x^2$\n\n| 中文 | 字体 |\n|---|---|\n|公式|$x^2$|",
    extensions:["math"],conceal:true,width:"100%",
    renderBlock:createLumenMarkdownRenderer(output.renderer,()=>"#ffffff",()=>undefined),
  })
  const snapshot=()=>pictures(markdown).map(p=>Buffer.from(p.image!.raw().data).toString("base64"))
  output.renderer.root.add(markdown)
  try {
    output.renderer.start()
    await output.waitForFrame(()=>pictures(markdown).length===3,{maxPasses:600})
    const before=snapshot()
    await writeFile(file,JSON.stringify({font:"Microsoft YaHei"}))
    await output.waitForFrame(()=>pictures(markdown).length===3 && snapshot()[2]!==before[2],{maxPasses:600})
    await writeFile(file,JSON.stringify({font:"SimSun"}))
    await output.waitForFrame(()=>pictures(markdown).length===3 && snapshot().every((s,i)=>s===before[i]),{maxPasses:600})
    expect(output.renderer.width).toBe(100)
    expect(output.captureCharFrame()).toContain("中文标题")
    expect(output.captureCharFrame()).toContain("中文字体测试")
    expect(output.captureCharFrame()).not.toContain("[Lumen:")
  } finally {output.renderer.destroy(); await writeFile(file,saved)}
},30000)

test("invalid math retains source and a visible rendering error",async()=>{
  const output=await createTestRenderer({width:80,height:20,remote:true})
  const markdown=new MarkdownRenderable(output.renderer,{
    syntaxStyle:SyntaxStyle.fromStyles({default:{fg:"#ffffff"}},output.renderer.nativeScene),
    content:"$$\n\\input{secret}\n$$",extensions:["math"],conceal:true,width:"100%",
    renderBlock:createLumenMarkdownRenderer(output.renderer,()=>"#ffffff",()=>undefined),
  })
  output.renderer.root.add(markdown)
  try {
    output.renderer.start()
    await output.waitForFrame(frame=>frame.includes("[Lumen:"),{maxPasses:600})
    expect(output.captureCharFrame()).toContain("secret")
    expect(pictures(markdown)).toHaveLength(0)
  } finally {output.renderer.destroy()}
},30000)

test("a reply image and streaming math remain in message order",async()=>{
  const output=await createTestRenderer({width:80,height:24,remote:true})
  const png=execFileSync(process.env.LUMEN_RICH_RENDERER!,[],{windowsHide:true,input:JSON.stringify({kind:"paragraph",source:"Image fixture",width:120,cell_height:20,foreground:"#ffffff"})}).toString("base64")
  const prefix=`![image](data:image/png;base64,${png})\n\n`
  const markdown=new MarkdownRenderable(output.renderer,{
    syntaxStyle:SyntaxStyle.fromStyles({default:{fg:"#ffffff"}},output.renderer.nativeScene),
    content:prefix+"Working $x",extensions:["math"],conceal:true,streaming:true,width:"100%",
    renderBlock:createLumenMarkdownRenderer(output.renderer,()=>"#ffffff",()=>undefined),
  })
  output.renderer.root.add(markdown)
  try {
    output.renderer.start()
    await output.waitForFrame(()=>pictures(markdown).length===1,{maxPasses:600})
    const imageY=pictures(markdown)[0].y
    const pixels=Buffer.from(pictures(markdown)[0].image!.raw().data)
    markdown.content=prefix+"Working $x^2$ done."
    markdown.streaming=false
    await output.waitForFrame(()=>pictures(markdown).length===2,{maxPasses:600})
    expect(Buffer.from(pictures(markdown)[0].image!.raw().data)).toEqual(pixels)
    expect(pictures(markdown)[0].y).toBe(imageY)
    expect(pictures(markdown)[1].y).toBeGreaterThan(imageY)
  } finally {output.renderer.destroy()}
},30000)

test("streamed display math renders after the closing delimiter arrives",async()=>{
  const output=await createTestRenderer({width:100,height:40,remote:true})
  const markdown=new MarkdownRenderable(output.renderer,{
    syntaxStyle:SyntaxStyle.fromStyles({default:{fg:"#ffffff"}},output.renderer.nativeScene),
    extensions:["math"],conceal:true,streaming:true,width:"100%",
    renderBlock:createLumenMarkdownRenderer(output.renderer,()=>"#ffffff",()=>undefined),
  })
  output.renderer.root.add(markdown)
  try {
    output.renderer.start()
    for(const content of ["Before.\n\n$$", "Before.\n\n$$\n\\int_0^1 x dx", "Before.\n\n$$\n\\int_0^1 x dx\n$$\n\nAfter."]) {
      markdown.content=content
      await output.renderOnce()
    }
    markdown.streaming=false
    await output.waitForFrame(()=>pictures(markdown).length===1,{maxPasses:600})
    expect(pictures(markdown)[0].height).toBeGreaterThan(0)
  } finally {output.renderer.destroy()}
},30000)
