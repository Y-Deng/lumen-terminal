// Original TUI in a real PTY and wgpu window; internal test events, not OS keyboard/IME.
import {spawn} from 'node:child_process';
import {readFile,writeFile,mkdir,stat} from 'node:fs/promises';
import {resolve,join} from 'node:path';
import {createHash} from 'node:crypto';
import {once} from 'node:events';
import {configParity} from '../../tests/opencode/config-parity.mjs';
import {sendEditorFixture} from '../../tests/opencode/editor-live.mjs';
const [exe,runtime,evidence,official]=process.argv.slice(2).map(x=>resolve(x));
if(!evidence)throw Error('Usage: lcode-smoke.mjs EXE RUNTIME NEW_EVIDENCE');
if(await stat(evidence).then(()=>true,()=>false))throw Error('Use a new evidence directory');
const service=evidence+'-fixture';
const navigation=!!process.env.LUMEN_LCODE_NAVIGATION_CHECK;
const documentDirectory=navigation?join(service,'project/edit'):service;
await mkdir(join(service,'config/opencode'),{recursive:true});
for(const name of ['data','cache','state','temp'])await mkdir(join(service,name));
if(navigation){
  for(const folder of ['chat','edit','figures'])await mkdir(join(service,'project',folder),{recursive:true});
  await writeFile(join(service,'project/.lumen-root'),'');
}
// Reproduce a populated OS temp directory without touching the user's real temp.
for(let offset=0;offset<4200;offset+=50)await Promise.all(Array.from({length:Math.min(50,4200-offset)},(_,i)=>writeFile(join(service,'temp',`aaa-unrelated-${String(offset+i).padStart(5,'0')}.tmp`),'')));
await writeFile(join(documentDirectory,'context 中文 [x].tex'),'original disk content\n');
const reply=join(service,'reply.md');
await writeFile(reply,'# 中文公式 $E=mc^2$\n\n中文字体 $\\frac{a+b}{c}$ and English words.\n\n| 名称 | 内容 |\n| --- | --- |\n| 能量 | $E=mc^2$ |\n| 积分 | $\\int_0^1 x dx$ |\n\n$$\n\\det(A)=\\sum_{\\sigma\\in S_n}\\operatorname{sgn}(\\sigma)\\prod_{i=1}^{n}a_{i,\\sigma(i)}\n$$\n\n![preview](photos/01-red.png)\n\n```rust\nprintln!("literal $x$");\n```\n\nLUMEN_REPLY_END\n');
const body=await readFile(reply,'utf8');
const photo='![preview](photos/01-red.png)';
await writeFile(reply,body.replace(photo,'').replace('中文字体',photo+'\n\n中文字体'));
if(process.env.LUMEN_LCODE_INLINE_CHECK)await writeFile(reply,[
  'PLAIN_MATCH 中文正文 English words 与普通回复使用相同的字体和间距。',
  'RICH_MATCH 中文正文 English words 与普通回复使用相同的字体和间距。公式 $f_b=c_b+a_b\\ell+b_bS+d_bX$ INLINE_END。',
  'TALL_START 高公式 $\\frac{\\sum_{i=1}^{n}a_i}{\\int_0^1 f(x)dx}$ 分式与积分的下部应完整。TALL_END',
  '长段落：'+ '中文与 English words 混排，换行后内容应完整显示。'.repeat(7)+' LONG_END',
  '- 列表内 $x^2$ 仍在正文旁边 LIST_END\n  - 嵌套公式 $\\frac{a}{b}$ NESTED_END',
  '> 引用内 $y^2$ 与正文对齐 QUOTE_END',
  'TAIL_NATIVE',
].join('\n\n'));
if(navigation)await writeFile(reply,[
  ...Array.from({length:58},(_,i)=>'LUMEN_NAV_'+String(i).padStart(2,'0')+' navigation fixture'),
  'LUMEN_NAV_TARGET '+String.fromCharCode(96)+'edit/context 中文 [x].tex:3:5'+String.fromCharCode(96),
  'LUMEN_NAV_END',
].join('\n\n'));
const provider=spawn(process.execPath,['tests/opencode/provider.mjs','0',join(service,'provider.jsonl'),reply],{windowsHide:true,stdio:['ignore','pipe','pipe']});
let app,parity,editorTask;
const editorAbort=new AbortController();
try {
  const port=await new Promise((resolve,reject)=>{
    const timer=setTimeout(()=>reject(Error('Provider startup timed out')),10000);
    provider.once('error',reject);
    provider.stdout.on('data',chunk=>{const match=chunk.toString().match(/ready (\d+)/);if(match){clearTimeout(timer);resolve(Number(match[1]))}});
  });
  await writeFile(join(service,'config/opencode/opencode.json'),JSON.stringify({model:'lumen-fixture/fixture',update:'disable',share:'disabled',snapshots:false,lsp:false,formatter:false,providers:{'lumen-fixture':{name:'Local fixture',env:['LUMEN_FIXTURE_KEY'],package:'@opencode/ai/providers/openai-compatible',settings:{baseURL:`http://127.0.0.1:${port}/v1`,encoding:'none'},models:{fixture:{name:'Fixture',limit:{context:32000,output:4000}}}}}},null,2));
  // Put the fixture credential only in service.env to exercise saved environment inheritance.
  await writeFile(join(service,'config/opencode/service.json'),JSON.stringify({env:{LUMEN_FIXTURE_KEY:'local-fixture-only'}}));
  const env={...process.env,LUMEN_LCODE_FIXTURE:service,XDG_CONFIG_HOME:join(service,'config'),XDG_DATA_HOME:join(service,'data'),XDG_CACHE_HOME:join(service,'cache'),XDG_STATE_HOME:join(service,'state'),TEMP:join(service,'temp'),TMP:join(service,'temp'),NO_PROXY:'localhost,127.0.0.1',OPENCODE_DISABLE_MODELS_FETCH:'1',OPENCODE_DISABLE_CLAUDE_CODE:'1'};
  for(const key of ['OPENCODE_CONFIG','OPENCODE_CONFIG_DIR','OPENCODE_CONFIG_CONTENT','OPENCODE_DB','OPENCODE_TUI_CHANNEL','OPENCODE_PASSWORD','OPENCODE_SERVER_PASSWORD','LUMEN_FIXTURE_KEY'])delete env[key];
  env.LUMEN_EDITOR_PANE_FIXTURE=resolve('tests/neovim/nvim_lcode_pane.lua');
  if(official)parity=await configParity({official,skin:join(runtime,'opencode/opencode.exe'),fixture:service,env});
  app=spawn(exe,['--runtime-dir',runtime,'--self-test',evidence],{windowsHide:true,stdio:['ignore','pipe','pipe'],env});
  editorTask=sendEditorFixture({service,documentDirectory,signal:editorAbort.signal}).catch(async error=>{
    const failure={error:String(error),stack:error.stack};
    await writeFile(join(service,'editor-driver-error.json'),JSON.stringify(failure,null,2));
    return failure;
  });
  let logs='';app.stdout.on('data',b=>logs+=b);app.stderr.on('data',b=>logs+=b);
  const timeout=setTimeout(()=>app.kill(),240000);
  const [exitStatus]=await once(app,'exit');clearTimeout(timeout);
  await writeFile(join(service,'application.log'),logs);
  const report=JSON.parse(await readFile(join(evidence,'result.json'),'utf8'));
  const hash=async p=>createHash('sha256').update(await readFile(p)).digest('hex');
  report.exitStatus=exitStatus;
  report.executableSha256=await hash(exe);
  report.runtimeHashes={};
  for(const file of ['bin/lcode.exe','bin/lumen-rich.exe','opencode/opencode.exe','integrations/nvim/lcode.lua','integrations/nvim/bootstrap.lua'])report.runtimeHashes[file]=await hash(join(runtime,file));
  if(navigation){
    for(const file of ['bin/lumen-media.exe','integrations/nvim/project.lua','integrations/nvim/lumen.lua','integrations/nvim/tex.lua','integrations/nvim/tikz.lua','integrations/nvim/media.lua'])report.runtimeHashes[file]=await hash(join(runtime,file));
  }
  report.providerRequests=(await readFile(join(service,'provider.jsonl'),'utf8').catch(()=>'' )).trim().split('\n').filter(Boolean).map(JSON.parse);
  if(exitStatus===0&&report.failure===null){
    const editor=await editorTask;
    if(editor.error)throw Error(editor.error);
    const submitted=JSON.stringify(report.providerRequests.filter(r=>r.event==='request').map(r=>r.user));
    for(const token of ['LUMEN_RICH_ACCEPTANCE','UNSAVED_CONTEXT','FOLLOWUP_QUESTION','context 中文 [x].tex','L1:C1','unsaved buffer snapshot'])if(!submitted.includes(token))throw Error('Submitted context missing: '+token);
    for(const p of [editor.descriptor,editor.inbox])if(await stat(p).then(()=>true,()=>false))throw Error('Editor bridge survived TUI exit: '+p);
    await writeFile(join(evidence,'editor-context.json'),JSON.stringify(editor,null,2));
    report.passed.push('Explicit Enter submits the original draft, selected file positions/content and subsequently typed question');
    report.passed.push('TUI exit removes its editor descriptor and inbox');
    const requests=report.providerRequests.filter(r=>r.event==='request');
    if(!requests.length||requests.some(r=>!r.authorized))throw Error('Saved service.env did not reach the local provider');
    report.savedServiceEnv=true;
    if(!official){
      const exists=p=>stat(p).then(()=>true,()=>false);
      if(!await exists(join(service,'data/opencode/opencode.db'))||await exists(join(service,'data/opencode/opencode-lumen.db'))||!await exists(join(service,'state/opencode/latest/tui'))||await exists(join(service,'state/opencode/service.json')))throw Error('Owned fallback used a separate channel or created a persistent daemon');
      report.canonicalOwnedFallback=true;
    }
  }
  await writeFile(join(evidence,'result.json'),JSON.stringify(report,null,2));
  if(exitStatus===0&&report.failure===null&&parity)await parity.finish(evidence);
  console.log(JSON.stringify({evidence,checks:report.passed.length,failure:report.failure,exitStatus}));
  if(exitStatus!==0||report.failure!==null)process.exitCode=1;
} finally {editorAbort.abort();app?.kill();provider.kill();parity?.stop();}
