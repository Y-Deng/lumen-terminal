import {readFile,readdir} from 'node:fs/promises';
import {createHash} from 'node:crypto';
import {execFileSync} from 'node:child_process';
import {resolve,join,relative} from 'node:path';
export const root=resolve(import.meta.dirname,'..');
export const sha256=data=>createHash('sha256').update(data).digest('hex');
const sourceFiles=['package.json','Cargo.toml','Cargo.lock','rust-toolchain.toml'];
const sourceDirectories=['apps','crates','integrations','extensions','tests','examples','platforms','tools','assets'];

export function sourceRevision(){
  const git=(...args)=>execFileSync('git',args,{cwd:root,encoding:'utf8',windowsHide:true}).trim();
  return {
    sourceCommit:git('rev-parse','HEAD'),
    sourceTree:git('rev-parse','HEAD^{tree}'),
    sourceDirty:git('status','--porcelain','--untracked-files=all','--',...sourceFiles,...sourceDirectories,'docs/USAGE.md')!=='',
  };
}

export async function fileHashes(base, paths=['.']){
  const hashes={};
  async function walk(dir){
    for(const entry of (await readdir(dir,{withFileTypes:true})).sort((a,b)=>a.name.localeCompare(b.name,'en'))){
      const file=join(dir,entry.name);
      if(entry.isDirectory())await walk(file);
      else if(entry.isFile())hashes[relative(base,file).replaceAll('\\','/')]=sha256(await readFile(file));
      else throw Error('Unexpected runtime entry: '+file);
    }
  }
  for(const path of paths)await walk(join(base,path));
  return hashes;
}

export async function sourceFingerprint({runeOnly=false}={}){
  const hash=createHash('sha256');
  async function walk(dir){
    for(const e of (await readdir(dir,{withFileTypes:true})).sort((a,b)=>a.name.localeCompare(b.name,'en'))){
      if(e.name==='target' || e.name==='__pycache__')continue;
      const file=join(dir,e.name);
      if(e.isDirectory())await walk(file);
      else if(e.isFile()){hash.update(relative(root,file).replaceAll('\\','/')+'\0');hash.update(await readFile(file));hash.update('\0');}
    }
  }
  for(const file of sourceFiles){
    hash.update(file+'\0');hash.update(await readFile(join(root,file)));hash.update('\0');
  }
  for(const dir of sourceDirectories){
    if (runeOnly && dir==='apps') {
      await walk(join(root,'apps/lumen-rune'));
      await walk(join(root,'apps/lumen-tools'));
    } else await walk(join(root,dir));
  }
  return hash.digest('hex');
}
