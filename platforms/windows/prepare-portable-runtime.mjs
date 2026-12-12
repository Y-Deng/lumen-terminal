// Build a new Windows runtime from verified upstream inputs, without a previous Lumen installation.
import {cp,mkdir,mkdtemp,readFile,realpath,rm,stat,writeFile} from 'node:fs/promises';
import {dirname,join,resolve,sep} from 'node:path';
import {execFileSync} from 'node:child_process';
import {root,fileHashes,sha256} from '../../tools/integrity.mjs';
import {windowsRuntimeInputs,windowsRuntimeVersions,windowsRuntimeDirectories} from './runtime-inputs.mjs';

if(process.platform!=='win32'||process.arch!=='x64')throw Error('Windows x64 runtime only');
const destination=resolve(process.argv[2]??join(root,'runtime/windows/prepared'));
const downloads=resolve(process.argv[3]??join(root,'runtime/windows/downloads'));
if(await stat(destination).then(()=>true,()=>false))throw Error('Choose a fresh runtime destination');
await mkdir(downloads,{recursive:true});
const sources=[];
for(const pin of windowsRuntimeInputs){
  const file=join(downloads,pin.file);
  let data;
  if(await stat(file).then(()=>true,()=>false))data=await readFile(file);
  else{
    data=execFileSync('curl.exe',['--fail','--location','--silent','--show-error',pin.url],
      {windowsHide:true,timeout:120000,maxBuffer:64*1024*1024});
    if(sha256(data)!==pin.sha256)throw Error('Downloaded archive hash mismatch: '+pin.file);
    await mkdir(dirname(file),{recursive:true});
    await writeFile(file,data,{flag:'wx'});
  }
  if(sha256(data)!==pin.sha256)throw Error('Cached input hash mismatch: '+pin.file);
  sources.push(file);
}

const cache=await realpath(downloads);
const scratch=await mkdtemp(join(cache,'extract-runtime-'));
try{
  const unpacked=[];
  for(const [index,name] of ['neovim','conpty','yazi'].entries()){
    const folder=join(scratch,name);
    await mkdir(folder);
    execFileSync('tar.exe',['-xf',sources[index],'-C',folder],{windowsHide:true,timeout:120000});
    unpacked.push(folder);
  }
  const [neovim,conpty,yazi]=unpacked;
  await mkdir(dirname(destination),{recursive:true});
  await mkdir(destination);
  await cp(join(neovim,'nvim-win64'),join(destination,'nvim'),{recursive:true,errorOnExist:true,force:false});
  await mkdir(join(destination,'conpty'));
  for(const name of ['conpty.dll','OpenConsole.exe']){
    const path=name==='conpty.dll'?'runtimes/win-x64/native':'build/native/runtimes/x64';
    await cp(join(conpty,path,name),join(destination,'conpty',name));
  }
  await cp(join(import.meta.dirname,'licenses/ConPTY.txt'),join(destination,'conpty/LICENSE'));
  await cp(join(import.meta.dirname,'licenses/Neovim.txt'),join(destination,'nvim/LICENSE.txt'));
  await mkdir(join(destination,'yazi'));
  for(const name of ['yazi.exe','ya.exe','LICENSE','README.md']){
    await cp(join(yazi,'yazi-x86_64-pc-windows-msvc',name),join(destination,'yazi',name));
  }
  for(const [index,pin] of windowsRuntimeInputs.entries()){
    if(index<3)continue;
    const path=pin.file.replace(/^yazi-assets\/yazi-mime\//,'mime-ext.yazi/').replace(/^yazi-assets\//,'');
    await mkdir(dirname(join(destination,path)),{recursive:true});
    await cp(sources[index],join(destination,path));
  }
  const files=await fileHashes(destination,windowsRuntimeDirectories);
  await writeFile(join(destination,'runtime-manifest.json'),JSON.stringify({
    platform:'windows-x64',versions:windowsRuntimeVersions,inputs:windowsRuntimeInputs,files,
  },null,2));
  console.log(JSON.stringify({destination,versions:windowsRuntimeVersions,fileCount:Object.keys(files).length}));
}finally{
  const verified=await realpath(scratch);
  if(!verified.startsWith(cache+sep+'extract-runtime-'))throw Error('Unexpected runtime extraction path');
  await rm(verified,{recursive:true});
}
