if(process.platform!=='win32')throw Error('Windows acceptance only; see platforms/linux and platforms/macos');
// Runs the app's explicit fixture-only acceptance mode, not OS UI automation.
import {spawnSync} from 'node:child_process';
import {readFile,writeFile,stat} from 'node:fs/promises';
import {resolve,join} from 'node:path';
import {createHash} from 'node:crypto';
const [executable,runtime,directory]=process.argv.slice(2).map(x=>resolve(x));
if(!directory)throw Error('Usage: node platforms/windows/smoke.mjs EXE RUNTIME NEW_DIRECTORY');
if(await stat(directory).then(()=>true,()=>false))throw Error('Use a NEW test directory');
const hash=createHash('sha256').update(await readFile(executable)).digest('hex');
const runtimeHashes={};
runtimeHashes['bin/lumen.exe']=createHash('sha256').update(await readFile(join(runtime,'bin/lumen.exe'))).digest('hex');
if(process.env.LUMEN_OBJECT_CHECK) {
  for(const file of ['sdk/lumen.py','sdk/lumen.hpp','examples/render.cpp','examples/render.py','integrations/nvim/lcode.lua']){
    runtimeHashes[file]=createHash('sha256').update(await readFile(join(runtime,file))).digest('hex');
  }
}
for(const file of ['bin/lumen-media.exe','bin/nvim.exe','integrations/display-metrics.json','integrations/nvim/display.lua','integrations/nvim/metrics.lua','integrations/nvim/bootstrap.lua','integrations/nvim/lumen.lua','integrations/nvim/media.lua','integrations/nvim/math.lua','integrations/nvim/windows.lua','integrations/nvim/tex.lua','integrations/nvim/lineheight.lua'])runtimeHashes[file]=createHash('sha256').update(await readFile(join(runtime,file))).digest('hex');
runtimeHashes['integrations/nvim/lcode.lua']=createHash('sha256').update(await readFile(join(runtime,'integrations/nvim/lcode.lua'))).digest('hex');
const result=spawnSync(executable,['--runtime-dir',runtime,'--self-test',directory],{windowsHide:true,encoding:'utf8',timeout:420000,maxBuffer:2*1024*1024});
const report=JSON.parse(await readFile(join(directory,'result.json'),'utf8').catch(()=>{throw Error(`No report: ${result.error??result.stderr??result.status}`);}));
report.executableSha256=hash;report.exitStatus=result.status;report.acceptanceMode='internal events + real PTY + wgpu screenshots; not OS keyboard/IME';
report.runtimeHashes=runtimeHashes;
await writeFile(join(directory,'result.json'),JSON.stringify(report,null,2));
console.log(JSON.stringify({directory,passed:report.passed.length,failure:report.failure,executableSha256:hash,status:result.status},null,2));
if(result.error||result.status!==0||report.failure!==null)process.exitCode=1;
