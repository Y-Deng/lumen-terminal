import test from 'node:test';
import assert from 'node:assert/strict';
import {mkdtemp,writeFile,unlink,rmdir,readFile} from 'node:fs/promises';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import {acquire,digest} from './download.mjs';
import {owner,aliases,catalog} from './components.mjs';
import pins from './build-inputs.json' with {type:'json'};
import {windowsRuntimeInputs} from './runtime-inputs.mjs';

test('each optional command owns its integration and runtime',()=>{
  const groups={
    nvim:['bin/nvim.exe','nvim/bin/nvim.exe','plugins/a/lua/b.lua','integrations/nvim/bootstrap.lua','nvim-sources.pack'],
    lcode:['extensions/lcode/bin/adapter.exe','extensions/lcode/opencode/opencode.exe','extensions/lcode/third-party/opencode/build.json'],
    yazi:['extensions/yazi/bin/adapter.exe','extensions/yazi/yazi/ya.exe','extensions/yazi/integrations/yazi/plugins/mime-ext.yazi/main.lua'],
    core:['bin/lumen-plugin.exe','bin/yazi.exe','bin/lcode.exe','integrations/shell/init.ps1','integrations/shell/yazi.ps1','Lumen-Rune.exe','conpty/conpty.dll','bin/lumen-preview.exe',...aliases],
  };
  const sizes={};
  for(const [group,paths] of Object.entries(groups)){
    if(group!=='core')paths.push('components/'+group+'.installed');
    for(const path of paths){assert.equal(owner(path),group);sizes[path]=10;}
  }
  const {components}=catalog('test',sizes);
  for(const [key,part] of Object.entries(components)){
    assert.deepEqual(Object.keys(part.files),groups[key]);
    assert.equal(part.required,['core','nvim'].includes(key));
  }
  for(const path of ['.env','plugins/../a','bin\\yazi.exe','plugins/{app}/bad','plugins/a:ads','bin/other.exe'])
    assert.throws(()=>owner(path));
});

test('all build inputs have HTTPS locations and SHA-256 locks',async()=>{
  const locks=JSON.parse(await readFile(new URL('../../integrations/nvim/plugins.lock.json',import.meta.url)));
  assert.equal(locks.length,34);
  for(const pin of [...windowsRuntimeInputs,...Object.values(pins),...locks]){
    assert.match(pin.url??pin.repository,/^https:\/\//);
    assert.match(pin.sha256??pin.archiveSha256,/^[0-9a-f]{64}$/);
  }
});

test('offline builds reject missing or corrupt downloads without overwriting the cache',async()=>{
  const dir=await mkdtemp(join(tmpdir(),'lumen-pin-')),path=join(dir,'input.zip');
  try{
    await writeFile(path,'valid');
    const pin={file:'input.zip',url:'https://example.invalid/archive',sha256:await digest(path)};
    assert.equal(await acquire(dir,pin,true),path);
    await writeFile(path,'corrupt');
    await assert.rejects(acquire(dir,pin,true),/hash mismatch/);
    assert.equal(await readFile(path,'utf8'),'corrupt');
    await assert.rejects(acquire(dir,{...pin,file:'missing.zip'},true),/Missing offline/);
    await assert.rejects(acquire(dir,{...pin,file:'../secret'},true),/Invalid/);
  }finally{await unlink(path);await rmdir(dir);}
});
