// Enforce real Cargo dependencies so shared logic cannot silently reacquire a GUI.
import assert from 'node:assert/strict';
import {execFileSync} from 'node:child_process';
import {readFile,readdir} from 'node:fs/promises';
import {join} from 'node:path';
import {manifest} from '../apps/lumen-rune/manifest.mjs';
import {root} from './integrity.mjs';
const cargo=(...args)=>execFileSync('cargo',args,{cwd:root,encoding:'utf8',windowsHide:true,maxBuffer:8e6});
const metadata=JSON.parse(cargo('metadata','--locked','--no-deps','--format-version','1'));
const allowed={
  'lumen-protocol':[], 'lumen-platform':['lumen-protocol'], 'lumen-media':['lumen-platform','lumen-protocol'],
  'lumen-core':['lumen-media','lumen-protocol'],
  'lumen-plugin-host':['lumen-platform','lumen-protocol'],
  'lumen-launchers':['lumen-platform','lumen-protocol'],
  'lumen-tools':['lumen-plugin-host','lumen-media'],
};
assert.equal(metadata.workspace_members.length,Object.keys(allowed).length);
assert.deepEqual(metadata.packages.filter(p=>metadata.workspace_default_members.includes(p.id))
  .map(p=>p.name).sort(),Object.keys(allowed).sort());
// Cover target-specific and transitive dependencies even on a different host.
for(const file of ['Cargo.lock','apps/lumen-rune/Cargo.lock']){
  assert.doesNotMatch(await readFile(join(root,file),'utf8'),/^name = "(?:lumen-iced|iced(?:_\w+)?)"/m,
    file+' must not depend on the retired Iced frontend or toolkit');
}
const workspaceTools=JSON.parse(await readFile(join(root,'package.json'),'utf8'));
for(const [name,script] of Object.entries(workspaceTools.scripts)){
  if(name!=='test:iced')assert.doesNotMatch(name+' '+script,/iced|lumen-desktop/i,
    'Only the explicit test:iced command may use Iced');
}
if(process.argv.includes('--rune')){
  const rune=JSON.parse(cargo('+1.99.1','metadata','--locked','--no-deps','--format-version','1',
    '--manifest-path',manifest));
  assert.equal(rune.packages.length,1);
  const [app]=rune.packages;
  assert.equal(app.default_run,'lumen-rune');
  assert.equal(metadata.packages.find(p=>p.name==='lumen-tools').version,workspaceTools.version,'Distribution version drift');
  assert.equal(app.version,workspaceTools.version,'Rune and workspace build identifiers disagree');
  assert.deepEqual(app.dependencies.filter(d=>d.path).map(d=>d.name).sort(),
    ['lumen-core','lumen-media','lumen-platform','lumen-plugin-host','lumen-tools','rune','rune-kit']);
  for(const dep of app.dependencies.filter(d=>d.name.startsWith('lumen-'))){
    assert.equal(join(dep.path,'Cargo.toml'),metadata.packages.find(p=>p.name===dep.name).manifest_path);
  }
  console.log('PASS: Rune uses the same core, media and platform crates as the root workspace');
}
for(const pkg of metadata.packages){
  assert.ok(pkg.name in allowed,'Unexpected workspace member '+pkg.name);
  assert.deepEqual(pkg.dependencies.filter(d=>d.path).map(d=>d.name).sort(),allowed[pkg.name].sort());
  assert.ok(!pkg.manifest_path.includes('legacy'));
}
const tree=cargo('tree','--locked','-p','lumen-core','-e','normal','--prefix','none');
assert.ok(!/^(rune(?:-\w+)*|iced(?:_\w+)?|wgpu(?:-\w+)?|tauri(?:-\w+)?) v/m.test(tree),'Shared core depends on a GUI/GPU');
const protocolTree=cargo('tree','--locked','-p','lumen-protocol','-e','normal','--prefix','none');
assert.ok(!/^(lumen-(?:core|media|platform)|iced|wgpu|typst|portable-pty) v/m.test(protocolTree),'Display contract acquired runtime dependencies');
const core=await readFile(join(root,'crates/lumen-core/src/core.rs'),'utf8');
assert.ok(!/opencode|lcode|if self\.presentation\.capture_keys.*cell_/i.test(core.split('#[cfg(test)]')[0]),'Application identity leaked into VT processing');
const geometry=await readFile(join(root,'crates/lumen-core/src/preview_layout.rs'),'utf8');
assert.ok(!/rune::|iced::|wgpu::/.test(geometry),'Preview geometry depends on a frontend');
async function check(dir){
  for(const e of await readdir(dir,{withFileTypes:true})){
    if(e.name==='target')continue;
    const p=join(dir,e.name);
    if(e.isDirectory())await check(p);
    else if(e.name.endsWith('.rs'))assert.ok(!/(src-tauri|legacy\/|lumen_iced::)/.test(await readFile(p,'utf8')),`Legacy/circular source reference in ${p}`);
  }
}
await check(join(root,'apps/lumen-rune'));await check(join(root,'crates'));
// Look at production code in every module, not just the core facade.
// Compatibility spellings live in the wire decoder; probes contain fixtures.
for(const [base,dirs] of [['crates',['lumen-plugin-host','lumen-core','lumen-platform','lumen-media']],['apps',['lumen-rune','lumen-tools']]]){
  for(const dir of dirs){
    const path=join(root,base,dir,'src');
    for(const file of await readdir(path,{recursive:true})){
      const rel=file.replaceAll('\\','/');
      if(!rel.endsWith('.rs')||/^(?:probe\/|probe\.rs|macos_probe\.rs|plugins\/tests\.rs)/.test(rel))continue;
      const src=(await readFile(join(path,file),'utf8')).replace(/^\s*\/\/.*$/gm,'').split(/#\[cfg\(test\)\]\s*mod /)[0];
      assert.doesNotMatch(src, /"(?:[^"\n]*[\\/])?(?:lcode|yazi|opencode|pi|nvim)(?:[.\/"-])|include_bytes!\(.*extensions\//i, 'Concrete application dependency in '+dir+'/'+file);
    }
  }
}
const hostTree=cargo('tree','--locked','-p','lumen-plugin-host','-e','normal','--prefix','none');
assert.doesNotMatch(hostTree,/^(lumen-(?:core|media|launchers|tools)|rune|wgpu|typst) v/m,'Plugin host acquired a UI, renderer or release dependency');
assert.doesNotMatch(tree,/^lumen-(plugin-host|launchers|tools) v/m,'VT core acquired a plugin dependency');
console.log('PASS: isolated plugin host, platform, launchers and release policy; GUI-independent core');
