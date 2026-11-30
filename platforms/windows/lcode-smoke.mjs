// Original TUI in a real PTY and wgpu window; internal test events, not OS keyboard/IME.
import {spawn} from 'node:child_process';
import {readFile,writeFile,mkdir,stat} from 'node:fs/promises';
import {resolve,join} from 'node:path';
import {createHash} from 'node:crypto';
import {once} from 'node:events';
const [exe,runtime,evidence]=process.argv.slice(2).map(x=>resolve(x));
if(!evidence)throw Error('Usage: lcode-smoke.mjs EXE RUNTIME NEW_EVIDENCE');
if(await stat(evidence).then(()=>true,()=>false))throw Error('Use a new evidence directory');
const service=evidence+'-fixture';
await mkdir(join(service,'config/opencode'),{recursive:true});
for(const name of ['data','cache','state','temp'])await mkdir(join(service,name));
const reply=join(service,'reply.md');
await writeFile(reply,'# 中文公式 $E=mc^2$\n\n中文字体 $\\frac{a+b}{c}$ and English words.\n\n| 名称 | 内容 |\n| --- | --- |\n| 能量 | $E=mc^2$ |\n| 积分 | $\\int_0^1 x dx$ |\n\n$$\n\\det(A)=\\sum_{\\sigma\\in S_n}\\operatorname{sgn}(\\sigma)\\prod_{i=1}^{n}a_{i,\\sigma(i)}\n$$\n\n![preview](photos/01-red.png)\n\n```rust\nprintln!("literal $x$");\n```\n\nLUMEN_REPLY_END\n');
const body=await readFile(reply,'utf8');
const photo='![preview](photos/01-red.png)';
await writeFile(reply,body.replace(photo,'').replace('中文字体',photo+'\n\n中文字体'));
const provider=spawn(process.execPath,['tests/opencode/provider.mjs','0',join(service,'provider.jsonl'),reply],{windowsHide:true,stdio:['ignore','pipe','pipe']});
let app;
try {
  const port=await new Promise((resolve,reject)=>{
    const timer=setTimeout(()=>reject(Error('Provider startup timed out')),10000);
    provider.once('error',reject);
    provider.stdout.on('data',chunk=>{const match=chunk.toString().match(/ready (\d+)/);if(match){clearTimeout(timer);resolve(Number(match[1]))}});
  });
  await writeFile(join(service,'config/opencode/opencode.json'),JSON.stringify({model:'lumen-fixture/fixture',update:'disable',share:'disabled',snapshots:false,lsp:false,formatter:false,providers:{'lumen-fixture':{name:'Local fixture',env:['LUMEN_FIXTURE_KEY'],package:'@opencode/ai/providers/openai-compatible',settings:{baseURL:`http://127.0.0.1:${port}/v1`,encoding:'none'},models:{fixture:{name:'Fixture',limit:{context:32000,output:4000}}}}}},null,2));
  app=spawn(exe,['--runtime-dir',runtime,'--self-test',evidence],{windowsHide:true,stdio:['ignore','pipe','pipe'],env:{...process.env,LUMEN_LCODE_FIXTURE:service,LUMEN_FIXTURE_KEY:'local-fixture-only',XDG_CONFIG_HOME:join(service,'config'),XDG_DATA_HOME:join(service,'data'),XDG_CACHE_HOME:join(service,'cache'),XDG_STATE_HOME:join(service,'state'),TEMP:join(service,'temp'),TMP:join(service,'temp'),NO_PROXY:'localhost,127.0.0.1'}});
  let logs='';app.stdout.on('data',b=>logs+=b);app.stderr.on('data',b=>logs+=b);
  const timeout=setTimeout(()=>app.kill(),240000);
  const [exitStatus]=await once(app,'exit');clearTimeout(timeout);
  await writeFile(join(service,'application.log'),logs);
  const report=JSON.parse(await readFile(join(evidence,'result.json'),'utf8'));
  const hash=async p=>createHash('sha256').update(await readFile(p)).digest('hex');
  report.exitStatus=exitStatus;
  report.executableSha256=await hash(exe);
  report.runtimeHashes={};
  for(const file of ['bin/lcode.exe','bin/lumen-rich.exe','opencode/opencode.exe'])report.runtimeHashes[file]=await hash(join(runtime,file));
  report.providerRequests=(await readFile(join(service,'provider.jsonl'),'utf8').catch(()=>'' )).trim().split('\n').filter(Boolean).map(JSON.parse);
  await writeFile(join(evidence,'result.json'),JSON.stringify(report,null,2));
  console.log(JSON.stringify({evidence,checks:report.passed.length,failure:report.failure,exitStatus}));
  if(exitStatus!==0||report.failure!==null)process.exitCode=1;
} finally {app?.kill();provider.kill();}
