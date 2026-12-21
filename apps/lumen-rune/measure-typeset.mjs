// CPU typesetting + serialization + file publication. Excludes the GUI and startup.
import {spawn} from "node:child_process"
import {mkdir,writeFile} from "node:fs/promises"
import {createInterface} from "node:readline"
import {join,resolve} from "node:path"
import {once} from "node:events"
const [a,b,out]=process.argv.slice(2).map(p=>resolve(p))
if(!out) throw Error('Usage: node measure-typeset.mjs BEFORE AFTER NEW-DIRECTORY')
await mkdir(out)
const batch=[{"format":"math","source":"\\frac{a+b}{c}","compact":true,"foreground":"#ffffff"},{"format":"math","source":"\\int_0^1 x^2\\,dx = \\frac{1}{3}\\tag{1}","compact":false,"foreground":"#ffffff"},{"format":"table","source":"{\"align\":[\"l\",\"c\"],\"rows\":[[\"Name\",\"Value\"],[\"Mass\",\"$\\\\frac{a}{b}$\"]]}","compact":false,"foreground":"#ffffff"},{"format":"heading","source":"{\"level\":1,\"text\":\"Energy $E=mc^2$\"}","compact":false,"foreground":"#ffffff"}]
// Use --cjk to measure Rune's default Windows selection and Chinese shaping.
if(process.argv.includes('--cjk')){
  for(const r of batch)r.font="Microsoft YaHei UI"
  batch[3].source=batch[3].source.replace("Energy","能量 Energy")
  batch[2].source=batch[2].source.replace("Name","名称")
}
const summary=xs=>{
  const s=[...xs].sort((a,b)=>a-b)
  return {n:s.length,medianMs:+((s[Math.floor(s.length/2)]+s[Math.floor((s.length-1)/2)])/2).toFixed(3),p95Ms:+s[Math.ceil(s.length*.95)-1].toFixed(3)}
}
const data={before:[],after:[]}
// Change all four inputs to measure new material as well as repeated views.
function varied(i){
  const items=structuredClone(batch)
  items[0].source+="+x_{"+i+"}"
  items[1].source=items[1].source.replace("tag{1}","tag{"+(i+1)+"}")
  items[2].source=items[2].source.replace("Mass","Mass "+i)
  items[3].source=items[3].source.replace("Energy","Energy "+i)
  return items
}
async function run(dir,group,round) {
  const root=join(out,group+"-"+round)
  await mkdir(root)
  const env={...process.env,LUMEN_HOME:dir,LUMEN_MATH_OWNER:"bede001122334455",LUMEN_MEDIA_DIR:root}
  delete env.LUMEN_RASTER_ONLY
  const p=spawn(join(dir,"bin/lumen-preview.exe"),["--math"],{env,windowsHide:true,stdio:["pipe","pipe","inherit"]})
  const exit=once(p,"exit")
  const reader=createInterface({input:p.stdout})[Symbol.asyncIterator]()
  const times=[],fresh=[]
  let sizes,first
  try{
    for(let i=0;i<50;i++) {
      const different=i>=2 && i%2===0
      const line=JSON.stringify(different?varied(i):batch)+"\n"
      const start=performance.now()
      p.stdin.write(line)
      const result=await reader.next()
      const took=performance.now()-start
      if(result.done)throw Error("Missing output")
      const rows=JSON.parse(result.value).results
      if(rows?.length!==batch.length || rows.some(r=>!r.id || !r.bytes || !r.vector))throw Error(result.value)
      if(!i){
        first=+took.toFixed(3)
        sizes=rows.map(r=>r.bytes)
      }else if(i>1) (different?fresh:times).push(took)
    }
  } finally {p.stdin.end()}
  if((await exit)[0]!==0)throw Error("Worker failed")
  data[group].push({firstMs:first,sizes,times,fresh})
}
for(let r=0;r<6;r++) {
  const pair=[[a,"before"],[b,"after"]]
  for(const [dir,group] of r%2?pair.reverse():pair) await run(dir,group,r)
}
const report={}
for(const [k,v] of Object.entries(data))report[k]={warm:summary(v.flatMap(t=>t.times)),fresh:summary(v.flatMap(t=>t.fresh)),first:summary(v.map(t=>t.firstMs)),bytes:v[0].sizes,bytesPerBatch:v[0].sizes.reduce((a,b)=>a+b)}
console.log(JSON.stringify(report))
await writeFile(join(out,"results.json"),JSON.stringify({batch,report,data},null,2))
