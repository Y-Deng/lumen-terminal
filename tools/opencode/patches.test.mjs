import test from 'node:test';
import assert from 'node:assert/strict';
import {mkdtemp,readFile,writeFile} from 'node:fs/promises';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import {transform,preparePatchPlan,writePatchPlan} from './patch-engine.mjs';

test('scoped patches preserve other components and are idempotent',()=>{
  const p={id:'display',scopeAfter:'function TextPart()',before:'renderBlock={original}',after:'renderBlock={lumen}'};
  const source='function Other(){renderBlock={original}}\nfunction TextPart(){renderBlock={original}}';
  const patched=transform(source,p);
  assert.ok(patched.startsWith('function Other(){renderBlock={original}}'));
  assert.equal(transform(patched,p),patched);
  assert.throws(()=>transform('function TextPart(){changed}',p),/context/);
  assert.throws(()=>transform('function TextPart(){renderBlock={original};renderBlock={original}}',p),/ambiguous/);
});
test('a late upstream mismatch leaves every source file untouched',async()=>{
  const dir=await mkdtemp(join(tmpdir(),'lumen-patches-'));
  await writeFile(join(dir,'first'),'before');await writeFile(join(dir,'last'),'upstream changed');
  const patches=[{id:'first',file:'first',before:'before',after:'after'},{id:'last',file:'last',before:'expected',after:'patched'}];
  await assert.rejects(preparePatchPlan(dir,patches),/last: upstream/);
  assert.equal(await readFile(join(dir,'first'),'utf8'),'before');
  await writeFile(join(dir,'last'),'expected');
  await writePatchPlan(dir,await preparePatchPlan(dir,patches));
  assert.equal(await readFile(join(dir,'first'),'utf8'),'after');
  assert.equal(await readFile(join(dir,'last'),'utf8'),'patched');
});
