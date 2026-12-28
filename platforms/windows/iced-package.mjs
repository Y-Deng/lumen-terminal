import {inputsFingerprint} from '../../tools/opencode/inputs.mjs';
// Assemble the native application and independently prepared upstream runtime.
import assert from 'node:assert/strict';
import {cp,mkdir,readFile,readdir,writeFile,stat} from 'node:fs/promises';
import {createHash} from 'node:crypto';
import {execFileSync} from 'node:child_process';
import {resolve,join,dirname,relative} from 'node:path';
import {sourceFingerprint,sourceRevision,fileHashes} from '../../tools/integrity.mjs';
import {windowsRuntimeInputs,windowsRuntimeVersions,windowsRuntimeDirectories} from './runtime-inputs.mjs';
const root=resolve(import.meta.dirname,'../..');
const source=resolve(process.argv[2]??join(root,'runtime/windows/prepared'));
// Archive only. For manual reproduction, build both workspaces into one target.
const manifest=join(root,'apps/lumen-desktop/Cargo.toml');
const version=(await readFile(manifest,'utf8')).match(/^version = "([^"]+)"/m)[1];
const destination=resolve(process.argv[3]??join(root,`../Lumen-Iced-${version}-windows-x64`));
const exe=resolve(process.argv[4]??join(root,'target/release/lumen-iced.exe'));
const plugins=resolve(process.argv[5]??join(root,'../../work/iced03-plugins'));
const launcher=join(dirname(exe),'lumen-nvim.exe');
const decoder=join(dirname(exe),'lumen-media.exe');
const yazi=join(dirname(exe),'lumen-yazi.exe');
const lcode=join(dirname(exe),'lumen-opencode.exe');
const rich=join(dirname(exe),'lumen-rich.exe');
const opencode=resolve(process.argv[6]??join(root,'../../work/opencode-4e517ca4987fd57daffef1b47dd16c31c165b114/packages/cli/lumen-dist/cli-windows-x64/bin/opencode.exe'));
const notices=resolve(process.argv[7]??join(root,'../../work/lcode-notices-r1'));
const provenance=JSON.parse(await readFile(join(notices,'build.json'),'utf8'));
const hashFile=async p=>createHash('sha256').update(await readFile(p)).digest('hex');
if(provenance.inputsSha256!==await inputsFingerprint()||provenance.executableSha256!==await hashFile(opencode)||provenance.adapterSha256!==await hashFile(join(root,'integrations/opencode/lumen-markdown.ts'))||provenance.prepareSha256!==await hashFile(join(root,'tools/prepare-opencode.mjs'))||provenance.lockSha256!==await hashFile(join(root,'integrations/opencode/build/pnpm-lock.yaml')))throw Error('OpenCode build provenance is stale');
if(process.platform!=='win32'||process.arch!=='x64')throw Error('Windows x64 assembly only');
if(destination===source||destination.startsWith(source+'\\')||source.startsWith(destination+'\\'))throw Error('Stable and native directories must be independent');
if(await stat(destination).then(()=>true,()=>false))throw Error('Destination already exists; choose a NEW directory');
const runtime=JSON.parse(await readFile(join(source,'runtime-manifest.json'),'utf8').catch(error=>{
  if(error.code==='ENOENT')throw Error('Prepare a pinned Windows runtime with platforms/windows/prepare-portable-runtime.mjs');
  throw error;
}));
assert.equal(runtime.platform,'windows-x64');
assert.deepEqual(runtime.inputs,windowsRuntimeInputs,'Runtime inputs do not match the pinned archives');
assert.deepEqual(runtime.versions,windowsRuntimeVersions,'Runtime versions do not match the lock');
assert.deepEqual(await fileHashes(source,windowsRuntimeDirectories),runtime.files,'Prepared runtime files changed');
for(const file of ['nvim/bin/nvim.exe','yazi/yazi.exe','conpty/conpty.dll','conpty/OpenConsole.exe'])await stat(join(source,file));
await stat(exe);
await stat(launcher);
await stat(decoder);
await stat(yazi);
await stat(lcode);await stat(rich);await stat(opencode);
const pluginInventory=JSON.parse(await readFile(join(plugins,'inventory.json'),'utf8'));
if(pluginInventory.length!==34)throw Error('Run prepare-lazy.mjs before packaging');
await mkdir(destination); // no recursive overwrite
await cp(exe,join(destination,'Lumen-Iced.exe'),{errorOnExist:true,force:false});
for(const folder of ['bin','integrations','third-party'])await mkdir(join(destination,folder));
for(const folder of ['conpty','nvim','yazi'])await cp(join(source,folder),join(destination,folder),{recursive:true,errorOnExist:true,force:false});
await cp(join(source,'runtime-manifest.json'),join(destination,'third-party/windows-runtime.json'));
// Only the NEW native package receives the isolated native math integration.
await cp(join(root,'integrations/nvim'),join(destination,'integrations/nvim'),{recursive:true,force:true});
await cp(join(root,'integrations/display-metrics.json'),join(destination,'integrations/display-metrics.json'),{force:true});
await cp(launcher,join(destination,'bin/nvim.exe'),{force:true});
await cp(yazi,join(destination,'bin/yazi.exe'),{force:true});
await cp(join(root,'integrations/yazi'),join(destination,'integrations/yazi'),{recursive:true,force:true});
await mkdir(join(destination,'integrations/yazi/plugins'),{recursive:true});
await cp(join(source,'mime-ext.yazi'),join(destination,'integrations/yazi/plugins/mime-ext.yazi'),{recursive:true,errorOnExist:true,force:false});
await cp(decoder,join(destination,'bin/lumen-media.exe'),{force:true});
await cp(lcode,join(destination,'bin/lcode.exe'),{force:true});
await cp(rich,join(destination,'bin/lumen-rich.exe'),{force:true});
await cp(join(dirname(exe),'lumen.exe'),join(destination,'bin/lumen.exe'));
await cp(join(root,'integrations/sdk'),join(destination,'sdk'),{recursive:true});
await mkdir(join(destination,'opencode'));
await cp(opencode,join(destination,'opencode/opencode.exe'),{errorOnExist:true,force:false});
await cp(join(root,'integrations/opencode/NOTICE.md'),join(destination,'third-party/OpenCode-Lumen.md'));
await cp(notices,join(destination,'third-party/opencode'),{recursive:true,errorOnExist:true,force:false});
await cp(join(plugins,'plugins'),join(destination,'plugins'),{recursive:true,errorOnExist:true,force:false,
  filter: path=>!/(^|[\\/])(tests?|\.github)([\\/]|$)/.test(relative(join(plugins,'plugins'),path))});
await cp(join(plugins,'inventory.json'),join(destination,'third-party/lazyvim-plugins.json'));
await cp(join(root,'examples'),join(destination,'examples'),{recursive:true,errorOnExist:true,force:false});
await cp(join(root,'docs/USAGE.md'),join(destination,'开始使用.md'));
// Include license files and metadata for the exact native Cargo graph. Stable
// runtime launcher notices are retained separately and may include extra entries.
const meta=JSON.parse(execFileSync('cargo',['metadata','--locked','--format-version','1','--filter-platform','x86_64-pc-windows-msvc','--manifest-path',manifest],{encoding:'utf8',maxBuffer:16*1024*1024,windowsHide:true}));
const included=new Set(meta.resolve.nodes.map(n=>n.id));
const inventory=[];
for(const p of meta.packages.filter(p=>p.source&&included.has(p.id))){
  const dir=dirname(p.manifest_path),names=(await readdir(dir)).filter(n=>/^(licen[sc]e|copying|copyright|notice)([._-]|$)/i.test(n));
  if(p.license_file&&!names.includes(p.license_file))names.push(p.license_file);
  const target=join(destination,'third-party/native-cargo',`${p.name}-${p.version}`);await mkdir(target,{recursive:true});
  for(const name of names){if(name.includes('..'))throw Error('Unexpected license path');await cp(join(dir,name),join(target,name),{recursive:true});}
  inventory.push({name:p.name,version:p.version,license:p.license,repository:p.repository,copied:names});
}
await writeFile(join(destination,'third-party/native-inventory.json'),JSON.stringify(inventory,null,2));
const hashes=await fileHashes(destination);
await writeFile(join(destination,'manifest.json'),JSON.stringify({
  version,channel:'iced-native-preview',platform:'windows-x64',backend:'Iced/wgpu + MiTeX/Typst',
  ...sourceRevision(),sourceSha256:await sourceFingerprint(),runtimeVersions:runtime.versions,files:hashes,
},null,2));
console.log(JSON.stringify({destination,fileCount:Object.keys(hashes).length,exeSha256:hashes['Lumen-Iced.exe']}));
