import {readFile,readdir} from 'node:fs/promises';
import {createHash} from 'node:crypto';
import {resolve,join,relative} from 'node:path';
export const root=resolve(import.meta.dirname,'..');
export const sha256=data=>createHash('sha256').update(data).digest('hex');
export async function sourceFingerprint(){
  const hash=createHash('sha256');
  async function walk(dir){
    for(const e of (await readdir(dir,{withFileTypes:true})).sort((a,b)=>a.name.localeCompare(b.name,'en'))){
      if(e.name==='target' || e.name==='__pycache__')continue;
      const file=join(dir,e.name);
      if(e.isDirectory())await walk(file);
      else if(e.isFile()){hash.update(relative(root,file).replaceAll('\\','/')+'\0');hash.update(await readFile(file));hash.update('\0');}
    }
  }
  for(const file of ['Cargo.toml','Cargo.lock','rust-toolchain.toml']){
    hash.update(file+'\0');hash.update(await readFile(join(root,file)));hash.update('\0');
  }
  for(const dir of ['apps','crates','integrations','tests','examples','platforms','tools','assets'])await walk(join(root,dir));
  return hash.digest('hex');
}
