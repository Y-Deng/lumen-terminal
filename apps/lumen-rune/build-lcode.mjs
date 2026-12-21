// Run with Node 22+ in a prepared, isolated OpenCode build tree (BUILD.md).
// The Rune plugin is overlaid at bundle time; the pinned Iced adapter is unchanged.
import { readFile, writeFile, unlink, access } from "node:fs/promises"
import { resolve, join, dirname } from "node:path"
import { fileURLToPath } from "node:url"
import { spawnSync } from "node:child_process"
import { randomUUID } from "node:crypto"
const app=dirname(fileURLToPath(import.meta.url))
const src=resolve(process.argv[2])
const out=process.argv[3]
if(!/^lumen-rune-[a-zA-Z0-9-]+$/.test(out)) throw Error("Use a new output name under packages/cli")
const cli=join(src,"packages/cli")
const target=join(cli,out)
if(dirname(target)!==cli || await access(target).then(()=>true,()=>false)) throw Error("Refusing to replace existing output")
const orig=await readFile(join(app,"../../integrations/opencode/lumen-markdown.ts"),"utf8")
if(orig.replaceAll("\r","")!==(await readFile(join(src,"packages/tui/src/plugin/lumen-markdown.ts"),"utf8")).replaceAll("\r",""))
  throw Error("Supply a prepared, matching adapter checkout")
const point="    const rich = enabled && render.conceal ?"
const contents=orig.replace(point,'    if(enabled && render.conceal){const view = vectorBlock(context,block,render,color); if(view) return view}\n'+point)
if(contents===orig)throw Error("Unrecognized adapter entry")
const script=await readFile(join(cli,"script/build.ts"),"utf8")
const overlay=contents+"\n"+await readFile(join(app,"lcode-vector.ts"),"utf8")
const setup='plugins: [\n      {name:"rune-typst",setup(b){b.onLoad({filter:/lumen-markdown\\.ts$/},args=>({contents:'+JSON.stringify(overlay)+',loader:"ts",resolveDir:path.dirname(args.path)}))}},\n      appAssetsPlugin,'
const code=script.replace(/plugins: \[\r?\n      appAssetsPlugin,/,()=>setup)
if(code===script)throw Error("Unrecognized bundler")
const entry=join(cli,"script","lumen-rune-"+randomUUID()+".ts")
await writeFile(entry,code,{flag:"wx"})
try {
  const result=spawnSync("bun",["--tsconfig-override","./lumen.tsconfig.json",entry,"--single","--skip-install","--skip-web-ui","--outdir="+out],{cwd:src,windowsHide:true,stdio:"inherit",
    env:{...process.env,OPENCODE_VERSION:"2.4.3-lumen.9",OPENCODE_CHANNEL:"latest",OPENCODE_TARGET:"windows-x64"}})
  if(result.error)throw result.error
  if(result.status!==0)throw Error("OpenCode build failed")
} finally {await unlink(entry)}
