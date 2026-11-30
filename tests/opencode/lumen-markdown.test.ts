import {expect, test} from "bun:test"
import {execFileSync} from "node:child_process"
import {readFile,writeFile} from "node:fs/promises"
import {join} from "node:path"
import {MarkdownRenderable, ImageRenderable, SyntaxStyle, type BaseRenderable, type MarkdownBlock} from "@opentui/core"
import {createTestRenderer} from "@opentui/core/testing"
import {createLumenMarkdownRenderer, richBlock} from "../src/plugin/lumen-markdown"

function pictures(node: BaseRenderable): ImageRenderable[] {
  return [...(node instanceof ImageRenderable ? [node] : []), ...node.getChildren().flatMap(pictures)]
}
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

test("existing Chinese paragraph, heading and table refresh after a font change without resizing",async()=>{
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
    await output.waitForFrame(()=>pictures(markdown).length===3 && snapshot().every((s,i)=>s!==before[i]),{maxPasses:600})
    await writeFile(file,JSON.stringify({font:"SimSun"}))
    await output.waitForFrame(()=>pictures(markdown).length===3 && snapshot().every((s,i)=>s===before[i]),{maxPasses:600})
    expect(output.renderer.width).toBe(100)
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
