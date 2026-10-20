// A WIP source/history backup, not a product build or a successful Linux test.
// Refuse existing destinations and dirty trees. Never alter release refs/files.
import {execFileSync} from 'node:child_process';
import {createHash} from 'node:crypto';
import {readFile,writeFile,mkdir,copyFile,stat} from 'node:fs/promises';
import {resolve,join} from 'node:path';
import {sourceFingerprint} from '../native/scripts/integrity.mjs';

const root=resolve(import.meta.dirname,'..');
const ref=process.argv[2];
if(!/^iced-linux-wip-\d{8}(?:-[a-z0-9-]+)?$/.test(ref??''))throw Error('Expected iced-linux-wip-YYYYMMDD[-suffix]');
const git=(args,cwd=root)=>execFileSync('git',args,{cwd,encoding:'utf8',windowsHide:true,maxBuffer:16*1024*1024}).trim();
if(git(['status','--porcelain']))throw Error('Commit all work before backup');
const commit=git(['rev-parse',`${ref}^{commit}`]);
if(git(['rev-parse','HEAD'])!==commit||git(['branch','--show-current'])!=='iced-linux')throw Error('Check out the exact WIP tip first');
const baselineRefs={
  'refs/heads/iced-native':'c184f22461a493236f8b27b1042d9df60e5bf192',
  'refs/tags/v0.10.0':'6e1c6d997beafb6bd5dc3ee53542addc382d207c',
  'refs/tags/iced-v0.7.6':'13b7689b6954d38422022cf35f9772c35a3db900',
};
// main is now Iced. Preserve original releases without freezing future main work.
git(['merge-base','--is-ancestor','iced-v0.7.6','main']);
git(['merge-base','--is-ancestor','v0.10.0','deprecated-tauri']);
git(['diff','--exit-code','v0.10.0','deprecated-tauri','--','.',':(exclude)**/*.md',':(exclude)*.md']);
const expectedRefs={
  ...baselineRefs,
  'refs/heads/main':git(['rev-parse','refs/heads/main']),
  'refs/heads/deprecated-tauri':git(['rev-parse','refs/heads/deprecated-tauri']),
  'refs/heads/iced-linux':commit,[`refs/tags/${ref}`]:git(['rev-parse',`refs/tags/${ref}`]),
};
const remoteOutput=git(['ls-remote','origin',...Object.keys(expectedRefs),`refs/tags/${ref}^{}`]);
const remoteRefs=Object.fromEntries(remoteOutput.split(/\r?\n/).filter(Boolean).map(s=>{const [oid,name]=s.split(/\s+/);return [name,oid];}));
for(const [name,oid] of Object.entries(expectedRefs)){
  if(git(['rev-parse',name])!==oid||remoteRefs[name]!==oid)throw Error('Local/remote ref mismatch: '+name);
}
if(remoteRefs[`refs/tags/${ref}^{}`]!==commit)throw Error('Remote annotated tag target mismatch');
const parent=resolve(root,'../../backups');
await mkdir(parent,{recursive:true});
const destination=join(parent,`${ref}-${commit.slice(0,7)}`);
await mkdir(destination); // EEXIST is intentional: never overwrite a backup.
const artifactHash=async p=>createHash('sha256').update(await readFile(p)).digest('hex');
const artifacts={};
const record=async name=>{
  const path=join(destination,name);
  artifacts[name]={sha256:await artifactHash(path),bytes:(await stat(path)).size};
};
const bundle=join(destination,'lumen-terminal.bundle');
git(['bundle','create',bundle,'--all']);
const bundleVerification=git(['bundle','verify',bundle]);
git(['archive','--format=zip',`--output=${join(destination,'source.zip')}`,'--prefix=lumen-terminal/',ref]);
await record('lumen-terminal.bundle');
await record('source.zip');
await mkdir(join(destination,'windows-baselines'));
for(const [name,expected] of [
  ['Lumen-Iced-0.7.6-windows-x64.zip','94d6c099c69da8a94ccf12dac057c0ced884f0562dc73aa4c7b07903857dc4d8'],
  ['Lumen-0.10.0-windows-x64.zip','c21aa58bded80b1dc73795349fdfcc317856cb5a3712a8015ee26301aa74a32e'],
]){
  const source=resolve(root,'..',name);
  if(await artifactHash(source)!==expected)throw Error('Windows baseline changed: '+name);
  const target=join(destination,'windows-baselines',name);
  await copyFile(source,target);
  if(await artifactHash(target)!==expected)throw Error('Windows backup copy mismatch: '+name);
  await record('windows-baselines/'+name);
}
// Restore source into a NEW directory and check complete Git object integrity.
const restore=join(destination,'restore-check');
git(['clone','--no-checkout',bundle,restore]);
git(['checkout','--detach',ref],restore);
const fsck=git(['fsck','--full'],restore);
if(git(['rev-parse','HEAD'],restore)!==commit||git(['status','--porcelain'],restore))throw Error('Restored source mismatch');
for(const name of ['TASK.md','STATUS.md','EVIDENCE.md','HANDOFF.md','native/src/platform.rs','native/src/pdf_unix.rs','native/src/bin/lumen-yazi.rs']){
  const expected=git(['rev-parse',`${commit}:${name}`]);
  if(git(['hash-object','--path='+name,name],restore)!==expected)throw Error('Restore failed: '+name);
}
// Check the archive contents against the exact committed blobs (no extraction).
if(process.platform==='win32'){
  const tree=git(['ls-tree','-rz','--full-tree',commit]).split('\0').filter(Boolean).map(line=>{
    const split=line.indexOf('\t'),meta=line.slice(0,split),path=line.slice(split+1);
    const [,kind,oid]=meta.split(' ');
    if(kind!=='blob')throw Error('Unsupported archive entry: '+line);
    return {path,oid};
  });
  await writeFile(join(destination,'source-tree.json'),JSON.stringify(tree,null,2)+'\n',{flag:'wx'});
  const quote=s=>"'"+s.replaceAll("'","''")+"'";
  const validation=`
$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.IO.Compression.FileSystem
$expected=@{}
foreach($item in (Get-Content -LiteralPath ${quote(join(destination,'source-tree.json'))} -Encoding UTF8 -Raw | ConvertFrom-Json)) { $expected['lumen-terminal/'+$item.path]=$item.oid }
$archive=[IO.Compression.ZipFile]::OpenRead(${quote(join(destination,'source.zip'))})
$count=0
try { foreach($entry in $archive.Entries) {
  if($entry.FullName.EndsWith('/')) { continue }
  if(!$expected.ContainsKey($entry.FullName)) { throw ('Unexpected ZIP entry: '+$entry.FullName) }
  $stream=$entry.Open(); $buffer=New-Object IO.MemoryStream
  try { $stream.CopyTo($buffer); $bytes=$buffer.ToArray() } finally { $stream.Dispose(); $buffer.Dispose() }
  # git archive applies this repository's *.ps1 eol=crlf attribute.
  # Compare canonical Git blob content, not the export's declared line endings.
  if($entry.FullName.EndsWith('.ps1')) { $bytes=[Text.Encoding]::UTF8.GetBytes([Text.Encoding]::UTF8.GetString($bytes).Replace(([char]13).ToString()+[char]10,([char]10).ToString())) }
  $header=[Text.Encoding]::UTF8.GetBytes('blob '+$bytes.Length+[char]0)
  $sha=[Security.Cryptography.SHA1]::Create()
  try { $actual=[BitConverter]::ToString($sha.ComputeHash([byte[]]($header+$bytes))).Replace('-','').ToLowerInvariant() } finally { $sha.Dispose() }
  if($actual -ne $expected[$entry.FullName]) { throw ('ZIP blob mismatch: '+$entry.FullName) }
  $expected.Remove($entry.FullName); $count++
}} finally { $archive.Dispose() }
if($expected.Count -ne 0) { throw 'ZIP missing committed files' }
Write-Output ('Verified archive blobs: '+$count)
`;
  const archiveVerification=execFileSync('powershell.exe',['-NoProfile','-NonInteractive','-Command',validation],{encoding:'utf8',windowsHide:true,timeout:120000}).trim();
  await writeFile(join(destination,'archive-verification.txt'),archiveVerification+'\n',{flag:'wx'});
}
const metadata={
  createdAt:new Date().toISOString(),kind:'unvalidated-linux-development-checkpoint',
  branch:'iced-linux',ref,commit,nativeSourceSha256:await sourceFingerprint(),
  linuxValidation:{compiled:false,guiTested:false,packaged:false},
  remote:{url:git(['remote','get-url','origin']),verifiedRefs:remoteRefs},
  protectedWindowsRefs:baselineRefs,artifacts,
  verification:{bundle:true,restoredCleanCheckout:true,gitFsck:true,linuxBuild:false},
};
await writeFile(join(destination,'backup.json'),JSON.stringify(metadata,null,2)+'\n',{flag:'wx'});
await writeFile(join(destination,'SHA256SUMS'),Object.entries(artifacts).map(([name,v])=>`${v.sha256}  ${name}`).join('\n')+'\n',{flag:'wx'});
await writeFile(join(destination,'git-verification.txt'),bundleVerification+'\n'+fsck+'\n',{flag:'wx'});
await writeFile(join(destination,'RESTORE.md'),`# Linux WIP source recovery\n\nLinux is NOT validated. This is not a Linux executable release.\n\nRef: ${ref}\nCommit: ${commit}\n\nIn a new directory:\n\n\`\`\`powershell\ngit clone "${bundle}" "<NEW_DIRECTORY>"\ngit -C "<NEW_DIRECTORY>" switch --detach ${ref}\ngit -C "<NEW_DIRECTORY>" fsck --full\n\`\`\`\n\nRead TASK.md, STATUS.md, EVIDENCE.md and HANDOFF.md before continuing.\nThe restore-check directory is an already-verified clean checkout; no Linux build was run.\nsource.zip contains committed source, not dependencies or untracked files.\nwindows-baselines contains unchanged Windows runtime ZIP copies; keep all extracted sibling files.\nOnly source branch/tag were pushed to GitHub; these backup ZIP/bundle assets were not uploaded as a Release.\n`,{flag:'wx'});
console.log(JSON.stringify({destination,...metadata},null,2));
