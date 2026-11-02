// Enforce real Cargo dependencies so shared logic cannot silently reacquire a GUI.
import assert from 'node:assert/strict';
import {execFileSync} from 'node:child_process';
import {readFile,readdir} from 'node:fs/promises';
import {join} from 'node:path';
import {root} from './integrity.mjs';
const cargo=(...args)=>execFileSync('cargo',args,{cwd:root,encoding:'utf8',windowsHide:true,maxBuffer:8e6});
const metadata=JSON.parse(cargo('metadata','--locked','--no-deps','--format-version','1'));
const allowed={
  'lumen-platform':[], 'lumen-media':['lumen-platform'],
  'lumen-core':['lumen-media'], 'lumen-iced':['lumen-core','lumen-media','lumen-platform'],
};
assert.equal(metadata.workspace_members.length,4);
for(const pkg of metadata.packages){
  assert.ok(pkg.name in allowed,'Unexpected workspace member '+pkg.name);
  assert.deepEqual(pkg.dependencies.filter(d=>d.path).map(d=>d.name).sort(),allowed[pkg.name].sort());
  assert.ok(!pkg.manifest_path.includes('legacy'));
}
const tree=cargo('tree','--locked','-p','lumen-core','-e','normal','--prefix','none');
assert.ok(!/^(iced(?:_\w+)?|wgpu(?:-\w+)?|tauri(?:-\w+)?) v/m.test(tree),'Shared core depends on a GUI/GPU');
async function check(dir){
  for(const e of await readdir(dir,{withFileTypes:true})){
    const p=join(dir,e.name);
    if(e.isDirectory())await check(p);
    else if(e.name.endsWith('.rs'))assert.ok(!/(src-tauri|legacy\/|lumen_iced::)/.test(await readFile(p,'utf8')),`Legacy/circular source reference in ${p}`);
  }
}
await check(join(root,'apps'));await check(join(root,'crates'));
console.log('PASS: four workspace packages, one-way dependencies, no Iced/wgpu/Tauri in core, no legacy source imports');
