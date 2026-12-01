// Validate the entire patch plan before writing any upstream source file.
import {readFile,writeFile} from 'node:fs/promises';
import {join} from 'node:path';
export function transform(text, patch) {
  const count = (s, token) => s.split(token).length - 1;
  if (patch.prepend) {
    const n=count(text,patch.prepend);
    if(n>1)throw Error(`${patch.id}: duplicate insertion`);
    return n ? text : patch.prepend+text;
  }
  let prefix='';
  if(patch.scopeAfter){
    const at=text.indexOf(patch.scopeAfter);
    if(at<0||count(text,patch.scopeAfter)!==1)throw Error(`${patch.id}: upstream scope changed`);
    prefix=text.slice(0,at);text=text.slice(at);
  }
  const after=count(text,patch.after);
  if(after===1)return prefix+text;
  if(after>1||count(text,patch.before)!==1)throw Error(`${patch.id}: upstream context missing or ambiguous`);
  return prefix+text.replace(patch.before,patch.after);
}
export async function preparePatchPlan(upstream, patches) {
  const files=new Map();
  for(const patch of patches){
    const prior=files.get(patch.file)??await readFile(join(upstream,patch.file),'utf8');
    files.set(patch.file,transform(prior,patch));
  }
  return files;
}
export async function writePatchPlan(upstream, files) {
  for(const [file,text] of files)await writeFile(join(upstream,file),text);
}
