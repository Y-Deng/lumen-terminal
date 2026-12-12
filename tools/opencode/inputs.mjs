import {readFile} from 'node:fs/promises';
import {join} from 'node:path';
import {createHash} from 'node:crypto';
import {root} from '../integrity.mjs';
// Changes in an imported patch or metric must invalidate build/test provenance.
export async function inputsFingerprint(){
  const hash=createHash('sha256');
  for(const file of ['tools/prepare-opencode.mjs','tools/opencode/patches.mjs',
    'tools/opencode/patch-engine.mjs','integrations/opencode/lumen-markdown.ts','integrations/opencode/lumen-inline.ts','integrations/opencode/lumen-editor.ts','integrations/opencode/lumen-editor-jump.tsx',
    'integrations/display-metrics.json','integrations/opencode/build/pnpm-lock.yaml',
    'integrations/opencode/build/pnpm-workspace.yaml','integrations/opencode/build/lumen.tsconfig.json']){
    hash.update(file+'\0');hash.update(await readFile(join(root,file)));hash.update('\0');
  }
  return hash.digest('hex');
}
