if(process.platform!=='win32')throw Error('Windows acceptance only; see platforms/linux and platforms/macos');
import {readFile,writeFile,readdir,cp,mkdir,stat,rename} from 'node:fs/promises';
import {createHash} from 'node:crypto';
import {execFileSync} from 'node:child_process';
import {resolve,join,relative,basename} from 'node:path';
import {sourceRevision} from '../../tools/integrity.mjs';
const [dir,evidence]=process.argv.slice(2).map(x=>resolve(x));
if(!evidence)throw Error('Usage: node platforms/windows/seal.mjs PORTABLE_DIRECTORY PASSED_TEST_DIRECTORY');
const hash=b=>createHash('sha256').update(b).digest('hex');
const report=JSON.parse(await readFile(join(evidence,'result.json'),'utf8'));
if(report.failure!==null||report.passed.length<114||report.exitStatus!==0||report.executableSha256!==hash(await readFile(join(dir,'Lumen-Iced.exe'))))throw Error('Acceptance missing, failed or stale');
const manifest=JSON.parse(await readFile(join(dir,'manifest.json'),'utf8'));
const verification=JSON.parse(await readFile(join(evidence,'verification.json'),'utf8'));
if(manifest.sourceCommit!==undefined){
  const current=sourceRevision();
  if(manifest.sourceDirty||current.sourceDirty||current.sourceCommit!==manifest.sourceCommit||current.sourceTree!==manifest.sourceTree)
    throw Error('Seal the release from its recorded, committed source');
  if(!manifest.files['third-party/windows-runtime.json']||!verification.mediaSplitCache)
    throw Error('Pinned runtime or split-media verification missing');
}
if(manifest.version==='0.9.0-dev.5'&&(!verification.startupHandshake||!verification.opencodePane||verification.opencodeChecks<12||verification.opencodeAdapterTests<60||verification.unitTests<110||report.passed.length<134))throw Error('Current-pane OpenCode acceptance missing');
if(manifest.version==='0.9.0-dev.6'&&(!verification.startupHandshake||!verification.opencodePane||verification.opencodeChecks<18||verification.opencodeAdapterTests<70||verification.opencodeMathCases!==36||verification.unitTests<118||report.passed.length<134))throw Error('Lcode font, density and math compatibility acceptance missing');
if(manifest.version==='0.9.0-dev.7'&&(!verification.startupHandshake||!verification.opencodePane||verification.opencodeChecks<20||verification.opencodeAdapterTests<70||verification.opencodeMathCases!==36||verification.unitTests<120||report.passed.length<134))throw Error('Alt F float toggle and Lcode regression acceptance missing');
if(manifest.version==='0.9.0-dev.8'&&(!verification.startupHandshake||!verification.opencodePane||verification.opencodeChecks<22||verification.opencodeAdapterTests<70||verification.opencodeMathCases!==36||verification.unitTests<120||report.passed.length<134||!verification.opencodeSharedService||verification.opencodeSharedConfigChecks!==6))throw Error('Shared OpenCode configuration and refined desktop acceptance missing');
if(manifest.version==='0.9.0-dev.9'&&(!verification.yaziCleanup||!verification.startupHandshake||!verification.opencodePane||verification.opencodeChecks<22||verification.opencodeAdapterTests<70||verification.opencodeMathCases!==36||verification.unitTests<124||report.passed.length<138||!verification.opencodeSharedService||verification.opencodeSharedConfigChecks!==6))throw Error('Yazi cleanup or shared OpenCode regression acceptance missing');
if(['0.9.0-dev.10','0.9.0-dev.11'].includes(manifest.version)&&(!verification.yaziCleanup||!verification.startupHandshake||!verification.opencodePane||verification.opencodeChecks<22||verification.opencodeAdapterTests<70||verification.opencodeMathCases!==36||verification.unitTests<124||report.passed.length<138||!verification.opencodeSharedService||verification.opencodeSharedConfigChecks!==6))throw Error('Render-boundary refactor regression acceptance missing');
if(['0.9.0-dev.11','0.9.0-dev.12'].includes(manifest.version)&&(!verification.displayClarity||verification.unitTests<126))throw Error('Display clarity and physical pixel regression acceptance missing');
if(manifest.version==='0.9.0-dev.12'&&(!verification.editorContext||verification.editorSelectionChecks!==12||verification.editorAdapterTests!==40||!verification.opencodeSharedService||verification.opencodeSharedConfigChecks!==6||verification.opencodeChecks<26||verification.opencodeAdapterTests<70||verification.opencodeMathCases!==36||!verification.yaziCleanup||!verification.startupHandshake||report.passed.length<138))throw Error('Neovim selection bridge or existing Windows regression acceptance missing');
if(manifest.version==='0.9.0-dev.13'&&(!verification.editorFloatingAndTabs||verification.editorSelectionChecks!==14||verification.editorAdapterTests!==40||!verification.opencodeSharedService||verification.opencodeSharedConfigChecks!==6||verification.opencodeChecks<29||verification.opencodeAdapterTests<70||verification.opencodeMathCases!==36||!verification.yaziCleanup||!verification.startupHandshake||!verification.displayClarity||verification.unitTests<128||report.passed.length<138))throw Error('Floating Neovim/Lcode, tab keys or Windows regression acceptance missing');
if(['0.9.0-dev.14','0.9.0-dev.15'].includes(manifest.version)&&(!verification.inlineNativeProse||!verification.editorFloatingAndTabs||verification.editorSelectionChecks!==14||verification.editorAdapterTests!==40||!verification.opencodeSharedService||verification.opencodeSharedConfigChecks!==6||verification.opencodeChecks<29||verification.opencodeAdapterTests<100||verification.opencodeMathCases!==36||!verification.yaziCleanup||!verification.startupHandshake||!verification.displayClarity||verification.unitTests<129||report.passed.length<138))throw Error('Native inline prose, measured math or Windows regression acceptance missing');
if(manifest.version==='0.9.0-dev.15'&&(!verification.altNInApplication||!verification.altNSharedService||verification.unitTests<131||verification.opencodeChecks<34))throw Error('Alt N tiled/floating application capture acceptance missing');
if(manifest.version==='0.9.0-dev.3'&&(!verification.startupHandshake||!verification.opencodeCompanion||verification.unitTests<104||report.passed.length<136))throw Error('Font/preview/startup acceptance missing');
if(manifest.version==='0.9.0-dev.4'&&(!verification.startupHandshake||!verification.opencodeNative||verification.unitTests<110||report.passed.length<136||!report.passed.some(s=>s.includes('full-width native client'))))throw Error('Native OpenCode acceptance missing');
if(!verification.sparseLineHeight||!verification.errorRecovery)throw Error('Sparse layout/error recovery verification missing');
if(!verification.inlineLineHeight)throw Error('Inline row-height verification missing');
if(verification.unitTests<93||!['normal','zen','split'].every(mode=>report.passed.some(s=>s.includes(`subscripts remain inline beside a sidebar in ${mode}`))))throw Error('0.7.9 occurrence/compact layout verification missing');
if(!verification.pdfReload||!verification.whichKeyOcclusion||!verification.workspaceExit||verification.unitTests<92)throw Error('0.7.8 regression verification missing');
if(!verification.idleGeometry||!verification.expandedCapacity||verification.unitTests<90)throw Error('0.7.7 position/capacity verification missing');
if(verification.unitTests<87||!verification.cursorReflow||!verification.popupStability||!verification.floatingKeyboard||!verification.exitLatency||!verification.clippy||!verification.nativeLua||!verification.nativeLayout||!verification.nativeDense||!verification.nativeImages||!verification.nativeRich||!verification.nativePdf||!verification.nativeImageOnly||!verification.nativeMathSize||!verification.lazyvim||verification.sourceSha256!==manifest.sourceSha256||verification.executableSha256!==report.executableSha256)throw Error('Unit/lint/source verification missing or stale');
if(Object.keys(report.exitTimingsMs??{}).length!==2||Object.values(report.exitTimingsMs).some(ms=>!Number.isFinite(ms)||ms>=750))throw Error('GUI exit latency missing or over budget');
for(const file of ['bin/lumen-media.exe','bin/nvim.exe','integrations/nvim/bootstrap.lua','integrations/nvim/lumen.lua','integrations/nvim/media.lua','integrations/nvim/math.lua','integrations/nvim/windows.lua','integrations/nvim/tex.lua','integrations/nvim/lineheight.lua'])if(report.runtimeHashes?.[file]!==manifest.files[file])throw Error('Runtime evidence stale: '+file);
if(manifest.channel!=='iced-native-preview')throw Error('Not a native preview package');
if(manifest.version==='0.9.0-dev.22'&&!verification.previewCachePressure)throw Error('Preview cache verification missing');
if(['0.9.0-dev.19','0.9.0-dev.20','0.9.0-dev.21','0.9.0-dev.22'].includes(manifest.version)){
  if(!verification.objectChecks || report.runtimeHashes?.['bin/lumen.exe']!==manifest.files['bin/lumen.exe'])throw Error('Inline shell objects not verified');
  const lcode=JSON.parse(await readFile(join(evidence,'lcode/result.json'),'utf8'));
  if(!lcode.passed.some(p=>p.startsWith('Ctrl+Shift+O appends selected reply TeX'))) throw Error('Object to draft acceptance missing');
}
for(const [name,expected] of Object.entries(manifest.files))if(hash(await readFile(join(dir,name)))!==expected)throw Error('Package modified: '+name);
const zip=dir+'.zip';
if(await stat(zip).then(()=>true,()=>false))throw Error('Archive exists; refusing to overwrite');
await mkdir(join(dir,'test-evidence')); // one-time sealing only
if(verification.objectChecks)await cp(join(evidence,'objects'),join(dir,'test-evidence/objects'),{recursive:true,errorOnExist:true,force:false});
if(verification.displayClarity)await cp(join(evidence,'display-clarity'),join(dir,'test-evidence/display-clarity'),{recursive:true,errorOnExist:true,force:false});
if(verification.inlineNativeProse)await cp(join(evidence,'lcode-inline'),join(dir,'test-evidence/lcode-inline'),{recursive:true,errorOnExist:true,force:false});
if(verification.opencodeMathCases)await cp(join(evidence,'math-corpus'),join(dir,'test-evidence/math-corpus'),{recursive:true,errorOnExist:true,force:false});
if(verification.opencodePane){
  for(const name of ['lcode','lcode-adapter'])await cp(join(evidence,name),join(dir,'test-evidence',name),{recursive:true,errorOnExist:true,force:false});
}
if(verification.opencodeSharedService)await cp(join(evidence,'lcode-shared'),join(dir,'test-evidence/lcode-shared'),{recursive:true,errorOnExist:true,force:false});
if(verification.opencodeNative)await cp(join(evidence,'opencode-native.log'),join(dir,'test-evidence/opencode-native.log'),{force:false,errorOnExist:true});
if(verification.startupHandshake)await cp(join(evidence,'startup-stress.log'),join(dir,'test-evidence/startup-stress.log'),{force:false,errorOnExist:true});
if(verification.editorContext)for(const name of ['editor-neovim.json','editor-neovim.log'])await cp(join(evidence,name),join(dir,'test-evidence',name),{force:false,errorOnExist:true});
if(verification.opencodeCompanion){
  for(const name of ['opencode-companion.log','display-regression.log'])await cp(join(evidence,name),join(dir,'test-evidence',name),{force:false,errorOnExist:true});
}
if(verification.opencodeTui){
  await mkdir(join(dir,'test-evidence/opencode'));
  for(const name of ['before.txt','after.txt','scrolled.txt','narrow.txt','wide.txt','modes.txt'])await cp(join(evidence,'opencode',name),join(dir,'test-evidence/opencode',name),{force:false,errorOnExist:true});
}
for(const name of ['result.json','verification.json','verification.log','exit-latency.json','lazyvim.json','lineheight-normal.json','lineheight-zen.json','lineheight-split.json','reflow-normal.json','reflow-zen.json','reflow-split.json','popup-normal.json','popup-zen.json','position-normal.json','position-zen.json','position-split.json',...(await readdir(evidence)).filter(n=>n.endsWith('.png'))])await cp(join(evidence,name),join(dir,'test-evidence',name),{force:false,errorOnExist:true});
async function visit(folder){for(const e of await readdir(folder,{withFileTypes:true})){const p=join(folder,e.name);if(e.isDirectory())await visit(p);else if(e.isFile()&&p!==join(dir,'manifest.json'))manifest.files[relative(dir,p).replaceAll('\\','/')]=hash(await readFile(p));}}
await visit(dir);manifest.acceptance={checks:report.passed.length,unitTests:verification.unitTests,nativeLua:true,lazyvim:true,clippy:true,osKeyboardAndImeTested:false};
await writeFile(join(dir,'manifest.json'),JSON.stringify(manifest,null,2));
const q=s=>"'"+s.replaceAll("'","''")+"'";
const pwsh=join(process.env.ProgramFiles??'C:/Program Files','PowerShell/7/pwsh.exe');
const shell=await stat(pwsh).then(s=>s.isFile(),()=>false)?pwsh:'powershell.exe';
const pending=zip+'.partial-'+process.pid;
execFileSync(shell,['-NoProfile','-NonInteractive','-Command',`$ErrorActionPreference='Stop'; Add-Type -AssemblyName System.IO.Compression.FileSystem; [IO.Compression.ZipFile]::CreateFromDirectory(${q(dir)},${q(pending)})`],{windowsHide:true,timeout:600000});
await rename(pending,zip);
const sha256=hash(await readFile(zip));
await writeFile(zip+'.sha256',`${sha256}  ${basename(zip)}\n`);
console.log(JSON.stringify({zip,sha256,fileCount:Object.keys(manifest.files).length},null,2));
