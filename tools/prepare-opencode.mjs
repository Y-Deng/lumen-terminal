// Keep the pinned upstream TUI. Validate all patches before changing its tree.
import {readFile,copyFile} from 'node:fs/promises';
import {resolve,join} from 'node:path';
import {patches} from './opencode/patches.mjs';
import {preparePatchPlan,writePatchPlan} from './opencode/patch-engine.mjs';
const upstream=resolve(process.argv[2]??'');
const root=resolve(import.meta.dirname,'..');
const pkg=JSON.parse(await readFile(join(upstream,'packages/tui/package.json'),'utf8'));
if(pkg.name!=='@opencode/tui'||pkg.version!=='2.4.3')throw Error('Expected pinned OpenCode 2.4.3 source');
const plan=await preparePatchPlan(upstream,patches);
if(!process.argv.includes('--check')){
  await writePatchPlan(upstream,plan);
  for(const [source,target] of [
    ['integrations/opencode/lumen-markdown.ts','packages/tui/src/plugin/lumen-markdown.ts'],
    ['integrations/opencode/lumen-inline.ts','packages/tui/src/plugin/lumen-inline.ts'],
    ['integrations/opencode/lumen-editor.ts','packages/tui/src/plugin/lumen-editor.ts'],
    ['integrations/opencode/lumen-editor-jump.tsx','packages/tui/src/plugin/lumen-editor-jump.tsx'],
    ['integrations/display-metrics.json','packages/tui/src/plugin/lumen-display.json'],
    ['tests/opencode/lumen-markdown.test.ts','packages/tui/test/lumen-markdown.test.ts'],
    ['tests/opencode/lumen-editor.test.ts','packages/tui/test/lumen-editor.test.ts'],
    ['tests/opencode/lumen-jump.test.ts','packages/tui/test/lumen-jump.test.ts'],
  ])await copyFile(join(root,source),join(upstream,target));
  for(const name of ['pnpm-lock.yaml','pnpm-workspace.yaml','lumen.tsconfig.json','lumen-adapter.tsconfig.json'])
    await copyFile(join(root,'integrations/opencode/build',name),join(upstream,name));
}
console.log(JSON.stringify({checked:patches.map(p=>p.id),files:plan.size,written:!process.argv.includes('--check')}));
