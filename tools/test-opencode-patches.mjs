// Exercise the complete patch set against the actual pinned source, not snippets.
import assert from 'node:assert/strict';
import {readFile,mkdir,writeFile} from 'node:fs/promises';
import {resolve,join,dirname} from 'node:path';
import {patches} from './opencode/patches.mjs';
import {preparePatchPlan} from './opencode/patch-engine.mjs';
import {sha256} from './integrity.mjs';
const [upstream,evidence]=process.argv.slice(2).map(p=>resolve(p));
if(!evidence)throw Error('Usage: test-opencode-patches.mjs PREPARED_UPSTREAM NEW_EVIDENCE');
await mkdir(evidence);
const prepared=new Map();
for(const p of patches)if(!prepared.has(p.file))prepared.set(p.file,await readFile(join(upstream,p.file),'utf8'));
const original=new Map(prepared);
for(const p of [...patches].reverse()){
  const s=original.get(p.file),token=p.prepend??p.after;
  assert.equal(s.split(token).length-1,1,`Prepared upstream mismatch: ${p.id}`);
  original.set(p.file,s.replace(token,p.prepend?'':p.before));
}
const pristine=join(evidence,'pristine');
for(const [file,text] of original){await mkdir(dirname(join(pristine,file)),{recursive:true});await writeFile(join(pristine,file),text);}
const applied=await preparePatchPlan(pristine,patches);
assert.deepEqual(applied,prepared,'Refactor changed the pinned upstream behavior');
assert.deepEqual(await preparePatchPlan(upstream,patches),prepared,'Patches are not idempotent');
const hashes={};for(const [file,text] of prepared)hashes[file]=sha256(text);
const result={patches:patches.length,files:prepared.size,pristineRoundtrip:true,preparedIdempotent:true,exitStatus:0,hashes,
  scope:'Exact seven pinned upstream files, reconstructed pristine contexts; not a clean dependency installation'};
await writeFile(join(evidence,'result.json'),JSON.stringify(result,null,2));console.log(JSON.stringify(result));
