// Produce reproducible test evidence tied to the source and the tested EXE.
import {readFile,writeFile} from 'node:fs/promises';
import {spawnSync} from 'node:child_process';
import {resolve,join} from 'node:path';
import {root,sha256,sourceFingerprint} from './integrity.mjs';
const [exe,runtime,evidence]=process.argv.slice(2).map(x=>resolve(x));
if(!evidence)throw Error('Usage: verify.mjs EXE RUNTIME EXISTING_ACCEPTANCE_DIRECTORY');
const report=JSON.parse(await readFile(join(evidence,'result.json'),'utf8'));
const executableSha256=sha256(await readFile(exe));
if(report.failure!==null||report.executableSha256!==executableSha256)throw Error('Acceptance absent, failed, or stale');
const sourceSha256=await sourceFingerprint();
const run=(command,args,env={})=>{
  const p=spawnSync(command,args,{cwd:root,env:{...process.env,...env},encoding:'utf8',windowsHide:true,timeout:300000,maxBuffer:8*1024*1024});
  if(p.error||p.status!==0)throw Error(`${command} failed: ${p.error??''}\n${p.stdout}\n${p.stderr}`);
  return p.stdout+'\n'+p.stderr;
};
const unit=run('cargo',['test','--locked','--manifest-path','native/Cargo.toml','-j','4']);
const count=[...unit.matchAll(/test result: ok\. (\d+) passed; 0 failed/g)].reduce((n,m)=>n+Number(m[1]),0);
if(count<56)throw Error('Native unit test count missing');
const clippy=run('cargo',['clippy','--locked','--manifest-path','native/Cargo.toml','--all-targets','-j','4','--','-D','warnings']);
const lua=run(join(runtime,'nvim/bin/nvim.exe'),['--headless','-u','NONE','-n','-i','NONE','-l','native/tests/nvim_math.lua']);
if(!lua.includes('PASS: native math scanner'))throw Error('Lua scanner verification missing');
const images=run(join(runtime,'nvim/bin/nvim.exe'),['--headless','-u','NONE','-n','-i','NONE','-l','native/tests/nvim_images.lua'],{LUMEN_IMAGE_FIXTURES:evidence,LUMEN_HOME:runtime});
if(!images.includes('PASS: local image reads'))throw Error('Lua local image verification missing');
const lazy=run(join(runtime,'bin/nvim.exe'),['--headless','-i','NONE','-c',"lua dofile('native/tests/lazyvim.lua')"],{
  LUMEN_NVIM_STATE:join(evidence,'lazyvim-test-state'),LUMEN_TEST_REPORT:join(evidence,'lazyvim.json'),
  VIMINIT:'throw "HOST CONFIG MUST NOT LOAD"',NVIM_APPNAME:'nvim',
  XDG_CONFIG_HOME:join(evidence,'host-config-must-not-load')});
const lazyReport=JSON.parse(await readFile(join(evidence,'lazyvim.json'),'utf8'));
if(!lazyReport.passed)throw Error('Isolated LazyVim verification failed: '+lazyReport.error);
if(sourceSha256!==await sourceFingerprint())throw Error('Source changed during verification');
const summary={unitTests:count,clippy:true,nativeLua:true,nativeImages:true,lazyvim:true,sourceSha256,executableSha256};
for(const [file,hash] of Object.entries(report.runtimeHashes??{}))if(sha256(await readFile(join(runtime,file)))!==hash)throw Error('Tested runtime changed: '+file);
await writeFile(join(evidence,'verification.json'),JSON.stringify(summary,null,2));
await writeFile(join(evidence,'verification.log'),unit+'\n'+clippy+'\n'+lua+'\n'+images+'\n'+lazy);
console.log(JSON.stringify(summary,null,2));
