// A linked worktree may consume the primary checkout's verified patched
// sources read-only. Only a generated Cargo manifest and lock are local.
import {join, resolve} from 'node:path';
import {mkdirSync,readFileSync,writeFileSync,copyFileSync} from 'node:fs';
const app=import.meta.dirname;
const shared=process.env.LUMEN_RUNE_SHARED_INPUT;
export const input=resolve(shared || join(app,'../../runtime/lumen-rune-src-521264d-input'));
const local=join(app,'Cargo.toml');
export const manifest=shared?resolve(app,'../../runtime/rune-build/Cargo.toml'):local;
export function writeManifest(){
  if(!shared)return;
  const path=p=>JSON.stringify(resolve(app,p).replaceAll('\\','/'));
  const text=readFileSync(local,'utf8').replace(/path = "([^"]+)"/g,(_,src)=>
    'path = '+path(src.replace('../../runtime/lumen-rune-src-521264d-input',input)))
    .replace('[package]', '[package]\nbuild = '+path('build.rs'));
  const targets=['[lib]\npath = '+path('src/lib.rs'),
    '[[bin]]\nname = "lumen-rune"\npath = '+path('src/main.rs'),
    '[[bin]]\nname = "lumen-preview"\npath = '+path('src/bin/lumen-preview.rs')];
  mkdirSync(resolve(manifest,'..'),{recursive:true});
  writeFileSync(manifest,text+'\n'+targets.join('\n')+'\n');
  copyFileSync(join(app,'Cargo.lock'),resolve(manifest,'../Cargo.lock'));
}
