// Node 22+. Stage only the signed-off files in the dev.22 runtime inventory.
// Pre-populated files must match. Never overwrite an unrecognized installation.
import { readFile, mkdir, readdir, writeFile, stat } from 'node:fs/promises';
import { existsSync } from 'node:fs';
import { resolve, join, dirname, basename } from 'node:path';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { fileURLToPath } from 'node:url';

const app = dirname(fileURLToPath(import.meta.url));
const rune = resolve(app, '../../../lumen-rune-src-521264d');
const sha = data => createHash('sha256').update(data).digest('hex');
const [iced, exe, out, cli] = process.argv.slice(2).map(p => resolve(p));
if (!cli || existsSync(join(out, 'manifest.json')) || existsSync(join(out,'Lumen-Iced.exe')))
  throw Error('Provide dev.22, built Rune executable, new staging directory and the Rune Lcode binary.');
const run = (cmd, args, cwd) => execFileSync(cmd, args, {cwd, encoding:'utf8', windowsHide:true, maxBuffer:32*1024*1024});
const win=join(rune+'-input','crates/rune-window/src/win32');
const pointer=join(win,'pointer.rs');
const imeBlobs={
  'ime/mod.rs':'d3abc2aea4014440bcbeee79fe379a12201c3237',
  'wndproc.rs':'fd78d87a30b10493f0adc3c3518b0adfa87969c5',
  'state.rs':'c22a653c6eb290fe4cc6e4417561fe52c0fdc114',
  'lumen_ime.rs':run('git',['hash-object','--',join(app,'src/win32_ime.rs')],app).trim(),
};
for(const [file,id] of Object.entries(imeBlobs)){
  if(run('git',['hash-object','--',join(win,file)],app).trim()!==id)
    throw Error('Unexpected input source '+file);
}
const wheelBlob=run('git',['hash-object','--',pointer],app).trim();
if(wheelBlob!=='8b99560ac4783ce9d81909b6cb0fa4b903fcdf98') throw Error('Missing or unexpected patched Rune source');
const revision = run('git', ['rev-parse','HEAD'], rune).trim();
if (revision !== '521264d37095fc50112d955e08dfcfebd3f56433') throw Error('Unexpected Rune revision');
const dev = JSON.parse(await readFile(join(iced, 'manifest.json'), 'utf8'));
if (dev.sourceCommit !== 'c477d9a326fd52e2e84f403e563d3cbe047f06f9') throw Error('Expected Iced dev.22');
const meta = JSON.parse(run('cargo',['metadata','--locked','--offline','--format-version','1',
  '--filter-platform','x86_64-pc-windows-msvc','--manifest-path',join(app,'Cargo.toml')], app));
const allowed = /^(bin|conpty|examples|integrations|nvim|opencode|plugins|sdk|third-party|yazi)\//;
let count=0;
async function stage(rel, data, hash=sha(data)) {
  if (rel.split(/[\\/]/).some(s => !s || s==='..' || s.includes(':'))) throw Error(rel);
  const dest=join(out,rel);
  if (sha(data)!==hash) throw Error('Source mismatch '+rel);
  if (existsSync(dest)) {
    if (sha(await readFile(dest))!==hash) throw Error('Refusing to overwrite '+rel);
    return;
  }
  await mkdir(dirname(dest),{recursive:true});
  await writeFile(dest,data,{flag:'wx'});
}
const overrides=['lumen.lua','math.lua','media.lua','bootstrap.lua','lineheight.lua'].map(f=>'integrations/nvim/'+f);
// One sequential read for cold-start Lua modules. Keep original files for
// tooling, licenses and local changes. Never include the user's profile.
const modules = [], offsets = {};
let offset = 0;
const cliBytes=await readFile(cli);
const cliHash=sha(cliBytes);
const infoPath='third-party/opencode/build.json';
const baseInfo=await readFile(join(iced,infoPath));
if(sha(baseInfo)!==dev.files[infoPath])throw Error('OpenCode base metadata mismatch');
const base=JSON.parse(baseInfo);
if(base.commit!=='4e517ca4987fd57daffef1b47dd16c31c165b114'||base.executableSha256!==dev.files['opencode/opencode.exe'])
  throw Error('Unexpected OpenCode base revision');
for (const [rel, hash] of Object.entries(dev.files)) {
  if (!allowed.test(rel)) continue;
  if (rel===infoPath) {
    const {inputsSha256,adapterSha256,...shared}=base;
    const info={...shared,version:'2.4.3-lumen.9',executableSha256:cliHash,
      baseInputsSha256:inputsSha256,baseAdapterSha256:adapterSha256,
      overlaySha256:sha(await readFile(join(app,'lcode-vector.ts'))),
      buildScriptSha256:sha(await readFile(join(app,'build-lcode.mjs')))};
    await stage(rel,JSON.stringify(info,null,2)+'\n');
    continue;
  }
  if (rel === 'opencode/opencode.exe') {
    if (cliHash===hash || !cliBytes.includes(Buffer.from('--compose')))
      throw Error('Expected an OpenCode build with the Rune vector adapter');
    await stage(rel,cliBytes,cliHash);
    await stage('third-party/rune-lcode.json',JSON.stringify({
      version:'2.4.3-lumen.9',upstream:'4e517ca4987fd57daffef1b47dd16c31c165b114',
      adapter:'apps/lumen-rune/lcode-vector.ts',sha256:cliHash,supersedes:hash,
    },null,2)+'\n');
    continue;
  }
  if (rel==='bin/lumen-media.exe') {
    await stage(rel,await readFile(join(dirname(exe),'lumen-media.exe')));
    continue;
  }
  if (overrides.includes(rel)) {
    await stage(rel,await readFile(resolve(app,'../..',rel)));
    continue;
  }
  const data=await readFile(join(iced,rel));
  await stage(rel,data,hash);
  if (/^plugins\/[^/]+\/lua\/.+\.lua$/.test(rel)) {
    const stamp = (await stat(join(out,rel),{bigint:true})).mtimeNs;
    offsets[rel.slice(8)]=[offset,data.length,Number(stamp/1000000000n),Number(stamp%1000000000n)];
    modules.push(data);
    offset+=data.length;
  }
  count++;
}
await stage('nvim-sources.pack',Buffer.concat([Buffer.from(JSON.stringify(offsets)+'\n'),...modules]));
await stage('Lumen-Rune.exe',await readFile(exe));
await stage('bin/lumen-preview.exe',await readFile(join(dirname(exe),'lumen-preview.exe')));
await stage('integrations/nvim/worker.lua',await readFile(resolve(app,'../../integrations/nvim/worker.lua')));
await stage('integrations/nvim/reader.lua',await readFile(resolve(app,'../../integrations/nvim/reader.lua')));
await stage('integrations/nvim/tex_prose.lua',await readFile(resolve(app,'../../integrations/nvim/tex_prose.lua')));
for (const name of ['focus.lua','styles.lua']) {
  await stage('integrations/nvim/'+name,await readFile(resolve(app,'../../integrations/nvim',name)));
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
console.log({verifiedRuntimeFiles:count,sourceOverrides:overrides,packages:inventory.length,runeNotices:notices.length});
