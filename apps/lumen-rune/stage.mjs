import { readFile, mkdir, readdir, writeFile, stat, link, copyFile } from 'node:fs/promises';
import { existsSync } from 'node:fs';
import { resolve, join, dirname, basename } from 'node:path';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { fileURLToPath } from 'node:url';
import { inputsFingerprint } from '../../tools/opencode/inputs.mjs';

import {input,manifest} from './manifest.mjs';
const app = dirname(fileURLToPath(import.meta.url));
const localRune = resolve(app, '../../runtime/lumen-rune-src-521264d');
const rune = process.env.LUMEN_RUNE_CHECKOUT ? resolve(process.env.LUMEN_RUNE_CHECKOUT) : localRune;
const sha = data => createHash('sha256').update(data).digest('hex');
import {root,sourceRevision} from '../../tools/integrity.mjs';
import {catalog,aliases} from '../../platforms/windows/components.mjs';
import {windowsRuntimeVersions,windowsRuntimeInputs} from '../../platforms/windows/runtime-inputs.mjs';
import assert from 'node:assert/strict';
const [parts, exe, out] = process.argv.slice(2).map(p => resolve(p));
if(process.platform!=='win32'||!out || existsSync(out))throw Error('Expected prepared components, Rune executable and a fresh staging path');
const runtime=join(parts,'tools');
const json=async f=>JSON.parse(await readFile(f,'utf8'));
const version=(await json(join(root,'package.json'))).version;
const readVersion="$ErrorActionPreference='Stop';(Get-Item -LiteralPath $env:LUMEN_APP_BINARY).VersionInfo.ProductVersion";
const actual=execFileSync('pwsh.exe',['-NoProfile','-Command',readVersion],
  {env:{...process.env,LUMEN_APP_BINARY:exe},windowsHide:true,encoding:'utf8'}).trim();
assert.equal(actual,version,'Rebuild the native binaries before packaging');
const run = (cmd, args, cwd) => execFileSync(cmd, args, {cwd, encoding:'utf8', windowsHide:true, maxBuffer:32*1024*1024});
const win=join(input,'crates/rune-window/src/win32');
const pointer=join(win,'pointer.rs');
const imeBlobs={
  'ime/mod.rs':'d3abc2aea4014440bcbeee79fe379a12201c3237',
  'wndproc.rs':'fd78d87a30b10493f0adc3c3518b0adfa87969c5',
  'state.rs':'c22a653c6eb290fe4cc6e4417561fe52c0fdc114',
  'lumen_ime.rs':run('git',['hash-object','--',join(app,'src/win32_ime.rs')],app).trim(),
};
for(const [file,id] of Object.entries(imeBlobs)){
  if(run('git',['hash-object','--',join(win,file)],input).trim()!==id)
    throw Error('Unexpected input source '+file);
}
const wheelBlob=run('git',['hash-object','--',pointer],input).trim();
if(wheelBlob!=='8b99560ac4783ce9d81909b6cb0fa4b903fcdf98') throw Error('Missing or unexpected patched Rune source');
const revision = run('git', ['rev-parse','HEAD'], rune).trim();
if (revision !== '521264d37095fc50112d955e08dfcfebd3f56433') throw Error('Unexpected Rune revision');
const dev=await json(join(runtime,'runtime-manifest.json'));
assert.deepEqual(dev.inputs,windowsRuntimeInputs);
assert.deepEqual(dev.versions,windowsRuntimeVersions);
const plugins=await json(join(parts,'editor/inventory.json'));
assert.deepEqual(plugins,await json(join(root,'integrations/nvim/plugins.lock.json')));
const cli=join(parts,'opencode.exe');
const base=await json(join(parts,'notices/build.json'));
assert.equal(base.inputsSha256,await inputsFingerprint());
assert.equal(base.commit,'4e517ca4987fd57daffef1b47dd16c31c165b114');
const overlay=await json(join(parts,'overlay.json'));
assert.equal(overlay.overlay,sha(await readFile(join(app,'lcode-vector.ts'))));
assert.equal(overlay.builder,sha(await readFile(join(app,'build-lcode.mjs'))));
const meta = JSON.parse(run('cargo',['+1.99.1','metadata','--locked','--offline','--format-version','1',
  '--filter-platform','x86_64-pc-windows-msvc','--manifest-path',manifest], app));
const hashes={},sizes={};
await mkdir(out);
async function stage(rel,data,expected) {
  const hash=sha(data);
  if(expected!==undefined && expected!==hash)throw Error('Source mismatch '+rel);
  if(rel.split('/').some(s=>!s||s==='.'||s==='..'||/[\\:]/.test(s)))throw Error('Invalid path '+rel);
  const dest=join(out,rel);
  await mkdir(dirname(dest),{recursive:true});
  await writeFile(dest,data,{flag:'wx'});
  hashes[rel]=hash;sizes[rel]=Buffer.byteLength(data);
}
const record=(rel,obj)=>stage(rel,JSON.stringify(obj,null,2)+'\n');
const offsets={},modules=[];
let offset=0;
async function tree(folder,prefix) {
  for (const entry of (await readdir(folder,{withFileTypes:true})).sort((a,b)=>a.name.localeCompare(b.name,'en'))){
    const path=join(folder,entry.name),rel=prefix+'/'+entry.name;
    if(entry.isDirectory()){await tree(path,rel);continue;}
    if(!entry.isFile())throw Error('Unexpected link '+path);
    const data=await readFile(path);
    await stage(rel,data);
    if(/^plugins\/[^/]+\/lua\/.+\.lua$/.test(rel)){
      const stamp=(await stat(join(out,rel),{bigint:true})).mtimeNs;
      offsets[rel.slice(8)]=[offset,data.length,Number(stamp/1000000000n),Number(stamp%1000000000n)];
      modules.push(data);offset+=data.length;
    }
  }
}
for(const [rel,hash] of Object.entries(dev.files)){
  const file=rel.replace(/^mime-ext\.yazi\//,'integrations/yazi/plugins/mime-ext.yazi/');
  await stage(/^(yazi|integrations\/yazi)\//.test(file)?'extensions/yazi/'+file:file,await readFile(join(runtime,rel)),hash);
}
await record('third-party/windows-runtime.json',dev);
const sources=run('git',['ls-files','-z','--','integrations/nvim','integrations/yazi','integrations/shell','integrations/sdk','integrations/display-metrics.json','examples'],root);
for(const rel of sources.split('\0').filter(Boolean)){
  const file=rel.startsWith('integrations/yazi/')?'extensions/yazi/'+rel:rel.replace(/^integrations\/sdk\//,'sdk/');
  await stage(file,await readFile(join(root,rel)));
}
await tree(join(parts,'editor/plugins'),'plugins');
await record('third-party/lazyvim-plugins.json',plugins);
await stage('nvim-sources.pack',Buffer.concat([Buffer.from(JSON.stringify(offsets)+'\n'),...modules]));
await stage('extensions/lcode/opencode/opencode.exe',await readFile(cli),base.executableSha256);
await tree(join(parts,'notices'),'extensions/lcode/third-party/opencode');
await record('extensions/lcode/third-party/rune-lcode.json',{...base,...overlay});
await stage('extensions/lcode/third-party/OpenCode-Lumen.md',await readFile(join(root,'integrations/opencode/NOTICE.md')));
await stage('Lumen-Rune.exe',await readFile(exe));
// Shell aliases are small generic dispatchers. Native adapters and their
// resources remain self-contained inside replaceable, signed-off packages.
for(const [id,binary] of Object.entries({yazi:'lumen-yazi',lcode:'lumen-opencode'})){
  const prefix='extensions/'+id+'/';
  await stage(prefix+'plugin.json',await readFile(join(root,prefix,'plugin.json')));
  const adapter=await readFile(join(dirname(exe),binary+'.exe'));
  await stage(prefix+'bin/adapter.exe',adapter);
  if(id==='yazi')await stage(prefix+'bin/pdftoppm.exe',adapter);
}
for(const [name,binary] of Object.entries({nvim:'lumen-nvim',yazi:'lumen-plugin',lcode:'lumen-plugin','lumen-plugin':'lumen-plugin','lumen-preview':'lumen-preview'})){
  await stage('bin/'+name+'.exe',await readFile(join(dirname(exe),binary+'.exe')));
}
const worker='bin/lumen-preview.exe';
for(const name of aliases){
  await link(join(out,worker),join(out,name)).catch(()=>copyFile(join(out,worker),join(out,name),1));
  hashes[name]=hashes[worker];sizes[name]=sizes[worker];
}
await stage('integrations/nvim/tex-colors.json',await readFile(resolve(app,'../../assets/tex-colors.json')));
await stage('sample.md',await readFile(join(app,'sample.md')));
await stage('third-party/rune-fonts/LICENSE-NerdFonts.txt',await readFile(join(app,'fonts/LICENSE-NerdFonts.txt')));
const notices=run('git',['ls-files','-z'],rune).split('\0').filter(f=>/license|notice|^ofl\.txt$|^copying/i.test(basename(f)));
for(const rel of notices) await stage('third-party/rune/'+rel,await readFile(join(rune,rel)));
const inventory=[];
for(const p of meta.packages) {
  const entry={name:p.name,version:p.version,license:p.license,repository:p.repository};
  if(p.source?.startsWith('registry+')) {
    const dir=dirname(p.manifest_path);
    const files=(await readdir(dir,{withFileTypes:true})).filter(f=>f.isFile() && /^(licen[sc]e|copying|notice|copyright|ofl)/i.test(f.name));
    entry.notices=[];
    for (const f of files) {
      const rel='third-party/rune-cargo/'+p.name+'-'+p.version+'/'+f.name;
      await stage(rel,await readFile(join(dir,f.name)));
      entry.notices.push(rel);
    }
  }
  inventory.push(entry);
}
await stage('third-party/rune-cargo.json',JSON.stringify({revision,wheelBlob,imeBlobs,inventory},null,2)+'\n');
for(const id of ['nvim','yazi','lcode'])await stage('components/'+id+'.installed',version);
await record('components.json',catalog(version,sizes));
await record('manifest.json',{version,platform:'windows-x64',...sourceRevision(),runtimeVersions:dev.versions,
  runeCommit:revision,files:{...hashes}});
console.log({version,files:Object.keys(hashes).length,plugins:plugins.length,packages:inventory.length});
