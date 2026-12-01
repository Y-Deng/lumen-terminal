import {readFile,writeFile,readdir,mkdtemp,stat} from 'node:fs/promises';
import {join,resolve} from 'node:path';
import {spawn} from 'node:child_process';
import {once} from 'node:events';
export async function sendEditorFixture({service,runtime,env,signal}) {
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
      if(value?.ready){descriptor=value;root=candidate;break;}
    }
    if(signal.aborted||Date.now()>deadline)throw Error('Lcode bridge descriptor not ready');
    if(!descriptor)await pause();
  }
  const media=await mkdtemp(join(service,'temp/lumen-preview-editor-'));
  const file=join(service,'context 中文 [x].tex'),report=join(service,'editor-neovim.json');
  await writeFile(file,'original disk content\n');
  const child=spawn(join(runtime,'nvim/bin/nvim.exe'),['--headless','-u','NONE','-n','-i','NONE','-l',resolve('tests/neovim/nvim_lcode_live.lua')],{
    windowsHide:true,stdio:['ignore','pipe','pipe'],env:{...env,TERM_PROGRAM:'LumenIced',LUMEN_MEDIA_DIR:media,
      LUMEN_TEST_PLUGIN:join(runtime,'integrations/nvim/lcode.lua'),LUMEN_TEST_CWD:descriptor.cwd,LUMEN_TEST_FILE:file,LUMEN_TEST_REPORT:report}});
  const stop=()=>child.kill();signal.addEventListener('abort',stop,{once:true});
  const timer=setTimeout(stop,15000);
  let logs='';child.stdout.on('data',b=>logs+=b);child.stderr.on('data',b=>logs+=b);
  try {
    const [exitStatus]=await once(child,'exit');
    await writeFile(join(service,'editor-neovim.log'),logs);
    const result=JSON.parse(await readFile(report,'utf8'));
    if(exitStatus!==0||!result.ok||!result.diskUnchanged||!result.modified)throw Error('Neovim-to-Lcode selection failed: '+JSON.stringify(result));
    const sent={...result,exitStatus,descriptor:join(root,'lcode-editor.json'),inbox:join(root,descriptor.inbox),file};
    await writeFile(join(service,'editor-delivered.json'),JSON.stringify(sent));
    return sent;
  }finally{clearTimeout(timer);signal.removeEventListener('abort',stop);child.kill();}
}
