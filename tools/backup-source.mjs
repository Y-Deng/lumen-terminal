// Checkpoint source/history independently of whether an OS package exists.
import {execFileSync} from 'node:child_process';
import {mkdir,readFile,writeFile} from 'node:fs/promises';
import {join,resolve} from 'node:path';
import {createHash} from 'node:crypto';
const root=resolve(import.meta.dirname,'..');
const git=(...args)=>execFileSync('git',args,{cwd:root,encoding:'utf8',windowsHide:true}).trim();
if(git('status','--porcelain'))throw Error('Commit or preserve working changes before a source checkpoint');
const ref=process.argv[2]??'HEAD';
const commit=git('rev-parse','--verify',`${ref}^{commit}`);
const destination=resolve(root,'../backups',`Lumen-source-${commit.slice(0,12)}-${new Date().toISOString().replaceAll(/[:.]/g,'-')}`);
await mkdir(resolve(root,'../backups'),{recursive:true});
await mkdir(destination);
git('bundle','create',join(destination,'lumen-terminal.bundle'),'--all');
git('bundle','verify',join(destination,'lumen-terminal.bundle'));
git('archive','--format=zip','--prefix=lumen-terminal/',`--output=${join(destination,'source.zip')}`,commit);
const files={};
for(const name of ['lumen-terminal.bundle','source.zip']){
    const bytes=await readFile(join(destination,name));
    files[name]={sha256:createHash('sha256').update(bytes).digest('hex'),bytes:bytes.length};
}
const result={createdAt:new Date().toISOString(),ref,commit,tree:git('rev-parse',`${commit}^{tree}`),destination,files,
    scope:'source and complete Git history; no runtime binaries; restore not yet checked'};
await writeFile(join(destination,'backup.json'),JSON.stringify(result,null,2)+'\n');
console.log(JSON.stringify(result,null,2));
