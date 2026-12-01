import {inputsFingerprint} from './opencode/inputs.mjs';
// Record the built executable and ship upstream plus installed dependency notices.
import {readFile,readdir,stat,mkdir,cp,writeFile} from 'node:fs/promises';
import {resolve,join,dirname} from 'node:path';
import {createHash} from 'node:crypto';
const [source,output]=process.argv.slice(2).map(p=>resolve(p));
if(!output)throw Error('Usage: opencode-notices.mjs PINNED_UPSTREAM NEW_OUTPUT');
await mkdir(output); // never replace an existing evidence directory
const root=resolve(import.meta.dirname,'..');
const sha=async p=>createHash('sha256').update(await readFile(p)).digest('hex');
await cp(join(source,'LICENSE'),join(output,'OpenCode-LICENSE'));
const inventory=[];
async function packages(dir){
  for(const e of await readdir(dir,{withFileTypes:true}).catch(()=>[])){
    if(e.name.startsWith('.'))continue;
    const folder=join(dir,e.name);
    if(!e.isDirectory())continue;
    if(e.name.startsWith('@')){await packages(folder);continue;}
    const p=await readFile(join(folder,'package.json'),'utf8').then(JSON.parse,()=>null);
    if(!p)continue;
    const names=(await readdir(folder)).filter(n=>/^(license|licence|copying|copyright|notice)([._-]|$)/i.test(n));
    const target=join(output,'npm',`${p.name.replaceAll('/','__')}-${p.version}`);
    await mkdir(target,{recursive:true});
    for(const name of names)await cp(join(folder,name),join(target,name),{recursive:true});
    inventory.push({name:p.name,version:p.version,license:p.license??null,notices:names});
    await packages(join(folder,'node_modules'));
  }
}
await packages(join(source,'node_modules'));
await writeFile(join(output,'npm-inventory.json'),JSON.stringify({scope:'Installed build dependency superset; includes development packages, not a runtime reachability claim',packages:inventory},null,2));
const executable=process.argv[4]?resolve(process.argv[4]):join(source,'packages/cli/lumen-dist/cli-windows-x64/bin/opencode.exe');
const version=JSON.parse(await readFile(join(dirname(executable),'../package.json'),'utf8')).version;
await writeFile(join(output,'build.json'),JSON.stringify({inputsSha256:await inputsFingerprint(),upstream:'anomalyco/opencode',version,channel:'latest',commit:'4e517ca4987fd57daffef1b47dd16c31c165b114',sourceArchiveSha256:'61455037b4841ae09b28ffaa5d7e116d8aed9d17cd2e3cedc0013e0ef03312e5',bun:'1.4.4',platform:'windows-x64',executableSha256:await sha(executable),adapterSha256:await sha(join(root,'integrations/opencode/lumen-markdown.ts')),prepareSha256:await sha(join(root,'tools/prepare-opencode.mjs')),lockSha256:await sha(join(root,'integrations/opencode/build/pnpm-lock.yaml'))},null,2));
console.log(JSON.stringify({output,dependencies:inventory.length}));
