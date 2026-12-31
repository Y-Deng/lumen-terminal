// Windows x64 only. One entry point from a clean Git checkout through Setup.
import {parseArgs} from 'node:util';
import {execFileSync} from 'node:child_process';
import {resolve,join,dirname,basename} from 'node:path';
import {existsSync} from 'node:fs';
import {mkdir,mkdtemp,realpath,readdir,rmdir,unlink,readFile,stat} from 'node:fs/promises';
import {root} from '../../tools/integrity.mjs';

const {values}=parseArgs({options:{offline:{type:'boolean'},cache:{type:'string'},output:{type:'string'}}});
if (process.platform!=='win32'||process.arch!=='x64') throw Error('Windows x64 only');
const {version}=JSON.parse(await readFile(join(root,'package.json')));
const cache=resolve(values.cache??join(root,'runtime/windows/downloads'));
const output=resolve(values.output??join(root,'dist'));
const target=resolve(process.env.CARGO_TARGET_DIR??join(root,'apps/lumen-rune/target'));
const expected=join(output,'Lumen-Setup-'+version+'-windows-x64.exe');
if(existsSync(expected)||existsSync(expected+'.sha256'))throw Error('Choose a new --output directory');
const offline=values.offline?['--offline']:[];
const call=(exe,...args)=>execFileSync(exe,args,{cwd:root,windowsHide:true,stdio:'inherit',
  env:{...process.env,CARGO_TARGET_DIR:target,...(values.offline?{CARGO_NET_OFFLINE:'true'}:{})}});
const node=(script,...args)=>call(process.execPath,script,...args);
call('pwsh.exe','-NoProfile','-File','apps/lumen-rune/build.ps1',...(values.offline?['-Offline']:[]));
// Rust emits the multi-resolution setup icon next to the Windows resource.
const icons=[];
const dir=join(target,'release/build');
for(const entry of await readdir(dir)) {
  if(!entry.startsWith('lumen-rune-'))continue;
  const ico=join(dir,entry,'out/lumen.ico');
  if(existsSync(ico))icons.push({path:ico,mtime:(await stat(ico)).mtimeMs});
}
if(!icons.length)throw Error('Build did not generate an icon');
const parent=join(root,'runtime/windows');
await mkdir(parent,{recursive:true});
const temp=await mkdtemp(join(await realpath(parent),'setup-'));
const parts=join(temp,'inputs'), stage=join(temp,'stage');
async function discard(path) {
  // Only our fresh scratch tree, never the cache, target or delivery directory.
  if(await realpath(path)!==path)throw Error('Unexpected link: '+path);
  for (const entry of await readdir(path,{withFileTypes:true})) {
    const file=join(path,entry.name);
    if(entry.isDirectory()) await discard(file);
    else await unlink(file);
  }
  await rmdir(path);
}
try {
  node('platforms/windows/prepare-components.mjs',parts,cache,...offline);
  node('apps/lumen-rune/stage.mjs',parts,join(target,'release/lumen-rune.exe'),stage);
  node('platforms/windows/compile-setup.mjs',parts,stage,output,icons.sort((a,b)=>b.mtime-a.mtime)[0].path);
} finally {
  if(dirname(temp)===await realpath(parent)&&basename(temp).startsWith('setup-'))await discard(temp);
}
