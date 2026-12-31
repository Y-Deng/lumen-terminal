// Fetch only the supplied lockfile's exact revisions. No host editor data used.
// Reuse only verified archives. Installation builds extract into fresh directories.
import {readFile,writeFile,mkdir,stat} from 'node:fs/promises';
import {resolve,join} from 'node:path';
import {execFileSync} from 'node:child_process';
import {fetchAll} from './download.mjs';
const root=resolve(import.meta.dirname,'../..');
const dest=resolve(process.argv[2]??join(root,'runtime/windows/editor'));
const cache=resolve(process.argv[3]??dest);
const offline=process.argv.includes('--offline');
const lock=JSON.parse(await readFile(join(root,'integrations/nvim/profile/lazy-lock.json'),'utf8'));
const verifiedPins=JSON.parse(await readFile(join(root,'integrations/nvim/plugins.lock.json'),'utf8'));
await mkdir(dest,{recursive:true});
const inventory=[];
const q=s=>"'"+s.replaceAll("'","''")+"'";
const inputs=verifiedPins.map(({name,repository,commit,archiveSha256})=>{
  if (!repository.startsWith('https://github.com/') || !/^[a-f0-9]{40}$/.test(commit) ||
      lock[name]?.commit!==commit)throw Error('Invalid pinned plugin '+name);
  return {file:name+'-'+commit+'.zip',sha256:archiveSha256,
    url:repository.replace('https://github.com/','https://codeload.github.com/')+'/zip/'+commit};
});
if(new Set(verifiedPins.map(p=>p.name)).size!==34 || verifiedPins.length!==34)
  throw Error('Incomplete LazyVim inventory');
const archives=await fetchAll(cache,inputs,offline);
for(const [index,pin] of verifiedPins.entries()){
  const {name,commit}=pin;
  const zip=archives[index], target=join(dest,'plugins',name);
  if(!await stat(target).then(()=>true,()=>false)){
    // Skip upstream test fixtures (some exceed Windows path limits); retain
    // runtime code, queries, docs, data and all license/notices. Reject zip-slip.
    execFileSync('pwsh.exe',['-NoProfile','-NonInteractive','-Command',
      `$ErrorActionPreference='Stop'; $archive=[IO.Compression.ZipFile]::OpenRead(${q(zip)}); try { foreach($entry in $archive.Entries) { $rel=($entry.FullName -split '/',2)[1]; if(!$rel -or $rel -match '(^|/)(tests?|\\.github)(/|$)' -or $rel.EndsWith('/')) { continue }; if($rel -match '(^|/)\\.\\.(/|$)' -or [IO.Path]::IsPathRooted($rel)) { throw 'Unsafe archive entry' }; $target=Join-Path ${q(target)} $rel; [IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($target)) | Out-Null; [IO.Compression.ZipFileExtensions]::ExtractToFile($entry,$target,$false) } } finally { $archive.Dispose() }`],{windowsHide:true,timeout:120000});
  }
  inventory.push(pin);
  console.log(name+' '+commit.slice(0,8));
}
await writeFile(join(dest,'inventory.json'),JSON.stringify(inventory,null,2));
console.log('PASS: '+inventory.length+' pinned offline plugins');
