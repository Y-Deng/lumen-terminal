// Exercise the packaged worker, not a substitute typesetter.
import {readFile,writeFile,mkdir} from 'node:fs/promises';
import {spawnSync} from 'node:child_process';
import {resolve,join} from 'node:path';
import {createHash} from 'node:crypto';
const [renderer,output]=process.argv.slice(2).map(p=>resolve(p));
if(!output)throw Error('Usage: test-rich-quality.mjs RICH_EXE NEW_EVIDENCE');
await mkdir(output);
const source=await readFile(new URL('../tests/opencode/math-corpus.json',import.meta.url));
const hash=b=>createHash('sha256').update(b).digest('hex');
const results=[];
for(const [index,[name,formula]] of JSON.parse(source).entries()){
  const run=spawnSync(renderer,[],{input:JSON.stringify({kind:'math',source:formula,width:900,cell_height:20,foreground:'#edf2f7',background:'#111318',font:'Microsoft YaHei'}),windowsHide:true,timeout:22000,maxBuffer:16*1024*1024});
  const result={name,exitStatus:run.status,error:run.error?.message??run.stderr.toString().trim()};
  if(run.status===0){
    const png=`${String(index+1).padStart(2,'0')}-${name.replaceAll(' ','-')}.png`;
    await writeFile(join(output,png),run.stdout);
    Object.assign(result,{png,sha256:hash(run.stdout),width:run.stdout.readUInt32BE(16),height:run.stdout.readUInt32BE(20)});
  }
  results.push(result);
}
const report={rendererSha256:hash(await readFile(renderer)),corpusSha256:hash(source),passed:results.filter(r=>r.exitStatus===0&&r.width===2700).length,total:results.length,results};
await writeFile(join(output,'result.json'),JSON.stringify(report,null,2));
console.log(JSON.stringify({output,passed:report.passed,total:report.total}));
if(report.passed!==report.total)process.exitCode=1;
