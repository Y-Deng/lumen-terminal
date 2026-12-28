import {inputsFingerprint} from '../../tools/opencode/inputs.mjs';
if(process.platform!=='win32')throw Error('Windows acceptance only; see platforms/linux and platforms/macos');
// Produce reproducible test evidence tied to the source and the tested EXE.
import {readFile,writeFile,cp} from 'node:fs/promises';
import {spawnSync} from 'node:child_process';
import {resolve,join} from 'node:path';
import {root,sha256,sourceFingerprint} from '../../tools/integrity.mjs';
const [exe,runtime,evidence]=process.argv.slice(2).map(x=>resolve(x));
if(!evidence)throw Error('Usage: verify.mjs EXE RUNTIME EXISTING_ACCEPTANCE_DIRECTORY');
const report=JSON.parse(await readFile(join(evidence,'result.json'),'utf8'));
const executableSha256=sha256(await readFile(exe));
if(report.failure!==null||report.executableSha256!==executableSha256)throw Error('Acceptance absent, failed, or stale');
const sourceSha256=await sourceFingerprint();
const yaziCleanup=['Yazi image-to-text','Yazi floating image-to-text','Yazi image-to-directory','Yazi zoom and rapid selection'].every(s=>report.passed.some(p=>p.startsWith(s)&&p.includes('SIXEL placements and screenshot pixels')));
if(!yaziCleanup)throw Error('Yazi text/directory/float/zoom cleanup evidence missing');
const run=(command,args,env={})=>{
  const p=spawnSync(command,args,{cwd:root,env:{...process.env,...env},encoding:'utf8',windowsHide:true,timeout:300000,maxBuffer:8*1024*1024});
  if(p.error||p.status!==0)throw Error(`${command} failed: ${p.error??''}\n${p.stdout}\n${p.stderr}`);
  return p.stdout+'\n'+p.stderr;
};
// This historical GUI harness is only used for explicit Iced comparisons.
const iced=['--manifest-path','apps/lumen-desktop/Cargo.toml'];
const unit=run('cargo',['test','--locked','--workspace','-j','4'])+
  run('cargo',['test','--locked',...iced,'-j','4']);
const count=[...unit.matchAll(/test result: ok\. (\d+) passed; 0 failed/g)].reduce((n,m)=>n+Number(m[1]),0);
if(count<87)throw Error('Native unit test count missing');
if(!report.passed.some(s=>s.includes('48-column split'))||!report.passed.some(s=>s.includes('prose baseline')))throw Error('Baseline/wrap GUI verification missing');
for(const mode of ['normal','zen','split']){
  const reflow=JSON.parse(await readFile(join(evidence,`reflow-${mode}.json`),'utf8'));
  if(reflow.error!==null||reflow.passed.length!==6)throw Error(`Cursor reflow/occurrence verification missing: ${mode}`);
  if(!report.passed.some(s=>s.includes(`subscripts remain inline beside a sidebar in ${mode}`)))throw Error(`Native compact placement evidence missing: ${mode}`);
}
for(const mode of ['normal','zen','split']){
  const lineheight=JSON.parse(await readFile(join(evidence,`lineheight-${mode}.json`),'utf8'));
  if(lineheight.error!==null||lineheight.passed.length!==8||!report.passed.some(s=>s.includes(`Inline line height ${mode}:`)))throw Error(`Inline row-height verification missing: ${mode}`);
  if(lineheight.offset!==({normal:36,zen:1000,split:10000})[mode]||lineheight.previewWarnings!==0)throw Error(`Sparse row/notification verification missing: ${mode}`);
}
for(const mode of ['normal','zen']){
  const popup=JSON.parse(await readFile(join(evidence,`popup-${mode}.json`),'utf8'));
  if(popup.error!==null||popup.passed.length!==5||popup.layoutClears!==0||popup.forcedRedraws!==0)throw Error(`Popup layout stability missing: ${mode}`);
}
if(!report.passed.some(s=>s.includes('Alt N creates three floating terminals'))||!report.passed.some(s=>s.includes('Closing the floating group returns focus')))throw Error('Floating keyboard verification missing');
for(const mode of ['normal','zen','split']){
  const position=JSON.parse(await readFile(join(evidence,`position-${mode}.json`),'utf8'));
  if(position.error!==null||position.passed.length!==4)throw Error(`Idle geometry verification missing: ${mode}`);
}
if(!report.passed.some(s=>s.includes('At least 12 real ConPTY terminals'))||!report.passed.some(s=>s.includes('Expanded-capacity terminal exits')))throw Error('Expanded-capacity PTY verification missing');
if(!['Native which-key normal','Native which-key zen','removes its tab','request native application shutdown'].every(s=>report.passed.some(p=>p.includes(s))))throw Error('0.7.8 popup/workspace verification missing');
const clippy=run('cargo',['clippy','--locked','--workspace','--all-targets','-j','4','--','-D','warnings'])+
  run('cargo',['clippy','--locked',...iced,'--all-targets','-j','4','--','-D','warnings']);
const exitLatency=run('cargo',['test','--locked','--offline',...iced,'-j','4','real_shell_exit_latency','--','--ignored','--nocapture','--test-threads=1'],{
  LUMEN_EXIT_TEST_RUNTIME:runtime,LUMEN_EXIT_TEST_REPORT:join(evidence,'exit-latency.json')});
const timings=JSON.parse(await readFile(join(evidence,'exit-latency.json'),'utf8'));
const startup=run('cargo',['test','--locked','--offline',...iced,'real_shell_startup_input_stress','--','--ignored','--nocapture'],{
  LUMEN_EXIT_TEST_RUNTIME:runtime,LUMEN_STARTUP_TEST_DIR:join(evidence,'startup-stress')});
if((startup.match(/PASS: twelve-shell first command and cleanup/g)??[]).length!==5)throw Error('Startup handshake stress missing');
await writeFile(join(evidence,'startup-stress.log'),startup);
if(timings.length!==3||timings.some(t=>!Number.isFinite(t.milliseconds)||t.milliseconds>=750))throw Error('Real ConPTY exit latency verification failed');
const lua=run(join(runtime,'nvim/bin/nvim.exe'),['--headless','-u','NONE','-n','-i','NONE','-l','tests/neovim/nvim_math.lua']);
if(!lua.includes('PASS: native math scanner'))throw Error('Lua scanner verification missing');
const layout=run(join(runtime,'nvim/bin/nvim.exe'),['--headless','-u','NONE','-n','-i','NONE','-l','tests/neovim/nvim_layout.lua'],{LUMEN_HOME:runtime});
const sparseLayout=run(join(runtime,'nvim/bin/nvim.exe'),['--headless','-u','NONE','-n','-i','NONE','-l','tests/neovim/nvim_lineheight.lua'],{LUMEN_HOME:runtime});
if(!sparseLayout.includes('PASS: sparse source rows')||!sparseLayout.includes('PASS: repeated layout errors notify once'))throw Error('Sparse layout/error recovery verification missing');
const position=run(join(runtime,'nvim/bin/nvim.exe'),['--headless','-u','NONE','-n','-i','NONE','-l','tests/neovim/nvim_position.lua'],{LUMEN_HOME:runtime});
if(!position.includes('PASS: idle geometry refresh'))throw Error('Idle geometry unit regression missing');
if(!layout.includes('PASS: prerendered compact slots'))throw Error('Lua layout verification missing');
if(!layout.includes('PASS: text-only edits retain marks; identical buffer replacement repairs invalid ranges'))throw Error('Incremental layout regression verification missing');
const dense=run(join(runtime,'nvim/bin/nvim.exe'),['--headless','-u','NONE','-n','-i','NONE','-l','tests/neovim/nvim_dense.lua'],{LUMEN_HOME:runtime});
if(!dense.includes('PASS: 256 formulas'))throw Error('Dense math/diagnostic verification missing');
const previewCache=run(join(runtime,'nvim/bin/nvim.exe'),['--headless','-u','NONE','-n','-i','NONE','-l','tests/neovim/nvim_cache.lua'],{LUMEN_HOME:runtime,LUMEN_IMAGE_FIXTURES:evidence});
if(!previewCache.includes('PASS: preview cache bytes'))throw Error('Preview cache pressure verification missing');
const images=run(join(runtime,'nvim/bin/nvim.exe'),['--headless','-u','NONE','-n','-i','NONE','-l','tests/neovim/nvim_images.lua'],{LUMEN_IMAGE_FIXTURES:evidence,LUMEN_HOME:runtime});
const splitMedia=run(join(runtime,'nvim/bin/nvim.exe'),['--headless','-u','NONE','-n','-i','NONE','-l','tests/neovim/nvim_media_splits.lua'],{LUMEN_IMAGE_FIXTURES:evidence,LUMEN_HOME:runtime});
if(!splitMedia.includes('PASS: nine visible images across splits'))throw Error('Split media cache regression failed');
const display=run(join(runtime,'nvim/bin/nvim.exe'),['--headless','-u','NONE','-n','-i','NONE','-l','tests/neovim/nvim_display.lua'],{LUMEN_IMAGE_FIXTURES:evidence,LUMEN_HOME:runtime});
if(!display.includes('PASS: Markdown heading/table')||!display.includes('PASS: sidebar focus'))throw Error('Viewer/display regression missing');
await writeFile(join(evidence,'display-regression.log'),display);
if(!images.includes('PASS: local image reads'))throw Error('Lua local image verification missing');
const rich=run(join(runtime,'nvim/bin/nvim.exe'),['--headless','-u','NONE','-n','-i','NONE','-l','tests/neovim/nvim_rich.lua'],{LUMEN_HOME:runtime});
if(!rich.includes('PASS: sidebar, popup clipping'))throw Error('Rich window/TeX verification missing');
const pdf=run(join(runtime,'nvim/bin/nvim.exe'),['--headless','-u','NONE','-n','-i','NONE','-l','tests/neovim/nvim_pdf.lua'],{LUMEN_IMAGE_FIXTURES:evidence,LUMEN_HOME:runtime});
if(!pdf.includes('PASS: PDF immediate paging keys'))throw Error('PDF navigation verification missing');
if(!pdf.includes('PASS: PDF preserves Space leader mappings'))throw Error('PDF leader-key regression verification missing');
if(!pdf.includes('PASS: PDF same-size external edits'))throw Error('PDF revision regression verification missing');
const imageOnly=run(join(runtime,'nvim/bin/nvim.exe'),['--headless','-u','NONE','-n','-i','NONE','-l','tests/neovim/nvim_image_only.lua'],{LUMEN_HOME:runtime});
if(!imageOnly.includes('PASS: image-only TeX preview'))throw Error('Image-only math regression verification missing');
const mathSize=run(join(runtime,'nvim/bin/nvim.exe'),['--headless','-u','NONE','-n','-i','NONE','-l','tests/neovim/nvim_math_size.lua'],{LUMEN_HOME:runtime});
if(!mathSize.includes('PASS: consistent math em'))throw Error('Math font-size regression verification missing');
const lazy=run(join(runtime,'bin/nvim.exe'),['--headless','-i','NONE','-c',"lua dofile('tests/neovim/lazyvim.lua')"],{
  LUMEN_NVIM_STATE:join(evidence,'lazyvim-test-state'),LUMEN_TEST_REPORT:join(evidence,'lazyvim.json'),
  VIMINIT:'throw "HOST CONFIG MUST NOT LOAD"',NVIM_APPNAME:'nvim',
  XDG_CONFIG_HOME:join(evidence,'host-config-must-not-load')});
const lazyReport=JSON.parse(await readFile(join(evidence,'lazyvim.json'),'utf8'));
if(!lazyReport.passed)throw Error('Isolated LazyVim verification failed: '+lazyReport.error);
if(sourceSha256!==await sourceFingerprint())throw Error('Source changed during verification');
const opencode=process.env.LUMEN_PROBE_OPENCODE ? run('cargo',['test','--locked','--offline',...iced,'-j','4','isolated_opencode_input','--','--ignored','--nocapture'],{LUMEN_PROBE_RUNTIME:runtime,LUMEN_PROBE_DIR:join(evidence,'opencode')}) : '';
if(process.env.LUMEN_OPENCODE_TEST_SESSION||process.env.LUMEN_NATIVE_TEST_DIR)
  throw Error('Retired OpenCode API client tests are in macos-dev-base-2026-12-01:legacy/opencode-api; use Lcode TUI acceptance');
const summary={unitTests:count,clippy:true,exitLatency:true,nativeLua:true,nativeLayout:true,nativeDense:true,nativeImages:true,nativeRich:true,nativePdf:true,nativeImageOnly:true,nativeMathSize:true,inlineLineHeight:true,sparseLineHeight:true,errorRecovery:true,cursorReflow:true,popupStability:true,floatingKeyboard:true,lazyvim:true,idleGeometry:true,expandedCapacity:true,pdfReload:true,whichKeyOcclusion:true,workspaceExit:true,opencodeTui:!!opencode,sourceSha256,executableSha256};
summary.mediaSplitCache=true;
summary.previewCachePressure=true;
if(process.env.LUMEN_CLARITY_EVIDENCE){
  const dir=resolve(process.env.LUMEN_CLARITY_EVIDENCE);
  const clarity=JSON.parse(await readFile(join(dir,'result.json'),'utf8'));
  if(clarity.failure!==null||clarity.exitStatus!==0||clarity.passed.length!==4||clarity.executableSha256!==executableSha256)throw Error('Display clarity captures failed or stale');
  for(const zoom of [100,120,150,200]){
    const metrics=JSON.parse(await readFile(join(dir,`clarity-${zoom}.json`),'utf8'));
    if(metrics.interfaceScale!==zoom/100||metrics.logicalFontSize!==14||metrics.cellWidth!==9||metrics.cellHeight!==20||metrics.monitorScale<=0||metrics.pixelScale!==metrics.monitorScale*metrics.interfaceScale)throw Error('Display clarity metrics changed');
    await readFile(join(dir,`clarity-${zoom}.png`));
  }
  await cp(dir,join(evidence,'display-clarity'),{recursive:true,filter:p=>p===dir||p.endsWith('.json')||/clarity-\d+\.png$/.test(p)});
  summary.displayClarity=true;
}
if(opencode)summary.opencodeExecutableSha256=sha256(await readFile(process.env.LUMEN_PROBE_OPENCODE));
if(process.env.LUMEN_INLINE_EVIDENCE){
  const dir=resolve(process.env.LUMEN_INLINE_EVIDENCE);
  const inline=JSON.parse(await readFile(join(dir,'result.json'),'utf8'));
  const layout=JSON.parse(await readFile(join(dir,'inline-layout.json'),'utf8'));
  if(inline.failure!==null||inline.exitStatus!==0||inline.executableSha256!==executableSha256||!layout.nativeBody||!inline.passed.some(s=>s.startsWith('Inline paragraphs, long tails'))||!inline.passed.some(s=>s.startsWith('200 percent narrow viewport'))||!inline.passed.some(s=>s.startsWith('Floating viewport scroll')))throw Error('Inline native prose GUI evidence failed/stale');
  for(const [file,expected] of Object.entries(inline.runtimeHashes))if(sha256(await readFile(join(runtime,file)))!==expected)throw Error('Inline runtime changed: '+file);
  for(const name of ['inline-100.png','inline-120.png','inline-split.png','inline-200.png','inline-floating-scroll.png'])await readFile(join(dir,name));
  await cp(dir,join(evidence,'lcode-inline'),{recursive:true,filter:p=>p===dir||p.endsWith('.json')||p.endsWith('.png')});
  summary.inlineNativeProse=true;
  summary.inlineProseChecks=inline.passed.length;
}
const editorLua=run(join(runtime,'nvim/bin/nvim.exe'),['--headless','-u','NONE','-n','-i','NONE','-l','tests/neovim/nvim_lcode.lua'],{TERM_PROGRAM:'LumenIced',LUMEN_SOURCE:root,LUMEN_TEST_REPORT:join(evidence,'editor-neovim.json')});
const editorResult=JSON.parse(await readFile(join(evidence,'editor-neovim.json'),'utf8'));
if(editorResult.error!==null||editorResult.passed.length!==14)throw Error('Neovim editor selection/discovery regression failed');
await writeFile(join(evidence,'editor-neovim.log'),editorLua);
summary.editorSelectionChecks=editorResult.passed.length;
summary.opencodeCompanion=false;
summary.opencodeNative=false;
summary.startupHandshake=true;
summary.yaziCleanup=yaziCleanup;
if(process.env.LUMEN_LCODE_EVIDENCE){
  const dir=resolve(process.env.LUMEN_LCODE_EVIDENCE);
  const lcode=JSON.parse(await readFile(join(dir,'result.json'),'utf8'));
  if(lcode.failure!==null||lcode.exitStatus!==0||lcode.passed.length<12||lcode.executableSha256!==executableSha256)throw Error('Current-pane OpenCode GUI acceptance failed/stale');
  for(const [file,expected] of Object.entries(lcode.runtimeHashes))if(sha256(await readFile(join(runtime,file)))!==expected)throw Error('OpenCode runtime changed: '+file);
  await cp(dir,join(evidence,'lcode'),{recursive:true,filter:p=>!p.endsWith('.bin')&&!p.includes('temp')&&!p.includes('photos')});
  const adapterDir=resolve(process.env.LUMEN_LCODE_ADAPTER_EVIDENCE??'missing-adapter-evidence');
  const adapter=JSON.parse(await readFile(join(adapterDir,'result.json'),'utf8'));
  if(adapter.inputsSha256!==await inputsFingerprint()||adapter.exitStatus!==0||adapter.count<60||!adapter.typecheck||adapter.rendererSha256!==lcode.runtimeHashes['bin/lumen-rich.exe']||adapter.adapterSha256!==sha256(await readFile(join(root,'integrations/opencode/lumen-markdown.ts')))||adapter.testsSha256!==sha256(await readFile(join(root,'tests/opencode/lumen-markdown.test.ts'))))throw Error('OpenCode adapter tests stale');
  await cp(adapterDir,join(evidence,'lcode-adapter'),{recursive:true});
  summary.opencodePane=true;
  summary.opencodeChecks=lcode.passed.length;
  summary.opencodeAdapterTests=adapter.count;
  const editor=JSON.parse(await readFile(join(dir,'editor-context.json'),'utf8'));
  if(!editor.ok||!editor.diskUnchanged||!editor.modified||!editor.acknowledged||!editor.realPane||editor.unrelatedEntries!==4200||lcode.passed.length<29||adapter.editorCount!==40||adapter.editorTestsSha256!==sha256(await readFile(join(root,'tests/opencode/lumen-editor.test.ts'))))throw Error('Editor context live or adapter regression missing');
  if(!lcode.passed.some(s=>s.startsWith('Ctrl T l and Ctrl T h'))||!lcode.passed.some(s=>s.includes('hidden floating Lcode beyond 4200')))throw Error('Floating editor and tab-key regression missing');
  summary.editorFloatingAndTabs=true;
  const altN = lcode.passed.some(s=>s.startsWith('Alt N creates a tiled terminal'))
    && lcode.passed.some(s=>s.startsWith('Alt N creates another floating terminal'))
    && lcode.passed.some(s=>s.startsWith('Exiting both Alt N shells'));
  summary.altNInApplication=altN;
  summary.editorContext=true;
  summary.editorAdapterTests=adapter.editorCount;
  if(process.env.LUMEN_LCODE_SHARED_EVIDENCE){
    const sharedDir=resolve(process.env.LUMEN_LCODE_SHARED_EVIDENCE);
    const shared=JSON.parse(await readFile(join(sharedDir,'result.json'),'utf8'));
    const parity=JSON.parse(await readFile(join(sharedDir,'config-parity.json'),'utf8'));
    if(shared.failure!==null||shared.exitStatus!==0||shared.passed.length<22||shared.executableSha256!==executableSha256||parity.passed.length!==6||!parity.serviceSurvived||!shared.savedServiceEnv||!lcode.savedServiceEnv||!lcode.canonicalOwnedFallback||parity.skinSha256!==lcode.runtimeHashes['opencode/opencode.exe'])throw Error('Shared OpenCode config/service acceptance failed or stale');
    for(const [file,expected] of Object.entries(shared.runtimeHashes))if(sha256(await readFile(join(runtime,file)))!==expected)throw Error('Shared OpenCode runtime changed: '+file);
    await cp(sharedDir,join(evidence,'lcode-shared'),{recursive:true,filter:p=>!p.endsWith('.bin')&&!p.includes('temp')&&!p.includes('photos')});
    const sharedEditor=JSON.parse(await readFile(join(sharedDir,'editor-context.json'),'utf8'));
    if(!sharedEditor.ok||!sharedEditor.acknowledged||!sharedEditor.realPane||sharedEditor.unrelatedEntries!==4200||shared.passed.length<29||!shared.passed.some(s=>s.startsWith('Ctrl T l and Ctrl T h')))throw Error('Shared service editor context acceptance missing');
    summary.opencodeSharedConfigChecks=parity.passed.length;
    summary.opencodeSharedService=true;
    summary.altNSharedService=shared.passed.some(s=>s.startsWith('Alt N creates a tiled terminal'))
      && shared.passed.some(s=>s.startsWith('Alt N creates another floating terminal'))
      && shared.passed.some(s=>s.startsWith('Exiting both Alt N shells'));
  }
  if(process.env.LUMEN_RICH_EVIDENCE){
    const qualityDir=resolve(process.env.LUMEN_RICH_EVIDENCE);
    const quality=JSON.parse(await readFile(join(qualityDir,'result.json'),'utf8'));
    if(quality.passed!==36||quality.total!==36||quality.rendererSha256!==lcode.runtimeHashes['bin/lumen-rich.exe']||quality.corpusSha256!==sha256(await readFile(join(root,'tests/opencode/math-corpus.json'))))throw Error('Math compatibility evidence failed/stale');
    for(const r of quality.results)if(r.exitStatus!==0||r.width!==2700||r.sha256!==sha256(await readFile(join(qualityDir,r.png))))throw Error('Math corpus image failed/stale: '+r.name);
    await cp(qualityDir,join(evidence,'math-corpus'),{recursive:true});
    summary.opencodeMathCases=quality.passed;
  }
}
for(const [file,hash] of Object.entries(report.runtimeHashes??{}))if(sha256(await readFile(join(runtime,file)))!==hash)throw Error('Tested runtime changed: '+file);
if(process.env.LUMEN_OBJECT_EVIDENCE) {
  const dir=resolve(process.env.LUMEN_OBJECT_EVIDENCE);
  const objects=JSON.parse(await readFile(join(dir,'result.json'),'utf8'));
  if (objects.failure!==null || objects.exitStatus!==0 || objects.executableSha256!==executableSha256 ||
      !objects.runtimeHashes['bin/lumen.exe'] || !['PowerShell returns','Scrollback brings back','Neovim inline','Confirmed transfer','Clear-Host'].every(s=>objects.passed.some(p=>p.startsWith(s)))) {
    throw Error('CLI and object-mode acceptance failed or stale');
  }
  for (const [file,hash] of Object.entries(objects.runtimeHashes)){
    if(sha256(await readFile(join(runtime,file)))!==hash)throw Error('Object-mode runtime changed: '+file);
  }
  for (const file of ['objects-demo.png','objects-badges.png','objects-zoom.png','objects-history.png','objects-neovim.png','objects-scratch.png']){
    if(!(await readFile(join(dir,file))).length)throw Error('Empty object screenshot: '+file);
  }
  await cp(dir,join(evidence,'objects'),{recursive:true,filter:p=>p===dir||p===join(dir,'result.json')||p===join(dir,'scratch-check.txt')||p.startsWith(join(dir,'objects-'))&&p.endsWith('.png')});
  summary.objectChecks=objects.passed.length;
  summary.sdkCheck=objects.passed.some(p=>p.startsWith('Python SDK')) && objects.passed.some(p=>p.startsWith('C++17 SDK')) && objects.passed.some(p=>p.startsWith('ArrowRight'));
}
await writeFile(join(evidence,'verification.json'),JSON.stringify(summary,null,2));
await writeFile(join(evidence,'verification.log'),unit+'\n'+clippy+'\n'+exitLatency+'\n'+lua+'\n'+layout+'\n'+sparseLayout+'\n'+position+'\n'+dense+'\n'+previewCache+'\n'+images+'\n'+splitMedia+'\n'+rich+'\n'+pdf+'\n'+imageOnly+'\n'+mathSize+'\n'+lazy+'\n'+opencode);
console.log(JSON.stringify(summary,null,2));
