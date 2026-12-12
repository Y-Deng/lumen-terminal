import {readFile,writeFile,readdir,stat} from 'node:fs/promises';
import {join} from 'node:path';
export async function sendEditorFixture({service,documentDirectory=service,signal}) {
  const pause=()=>new Promise(r=>setTimeout(r,100));
  const deadline=Date.now()+90000;
  while(!await stat(join(service,'editor-ready')).then(()=>true,()=>false)){
    if(signal.aborted||Date.now()>deadline)throw Error('Editor draft stage not reached');
    await pause();
  }
  let descriptor,root;
  while(!descriptor){
    for(const name of await readdir(join(service,'temp'))){
      if(!name.startsWith('lumen-preview-'))continue;
      const candidate=join(service,'temp',name);
      const value=await readFile(join(candidate,'lcode-editor.json'),'utf8').then(JSON.parse,()=>null);
      if(value?.v===1){descriptor=value;root=candidate;break;}
    }
    if(signal.aborted||Date.now()>deadline)throw Error('Lcode bridge descriptor not ready');
    if(!descriptor)await pause();
  }
  const file=join(documentDirectory,'context 中文 [x].tex'),report=join(service,'editor-neovim.json');
  while(!await stat(report).then(()=>true,()=>false)){
    if(signal.aborted||Date.now()>deadline)throw Error('Real Neovim pane did not acknowledge the visual shortcut');
    await pause();
  }
  const result=JSON.parse(await readFile(report,'utf8'));
  if(!result.ok||!result.diskUnchanged||!result.modified||!result.realPane)throw Error('Neovim-to-Lcode selection failed: '+JSON.stringify(result));
  const sent={...result,acknowledged:true,descriptor:join(root,'lcode-editor.json'),inbox:join(root,descriptor.inbox),file,unrelatedEntries:4200};
  await writeFile(join(service,'editor-delivered.json'),JSON.stringify(sent));
  return sent;
}
