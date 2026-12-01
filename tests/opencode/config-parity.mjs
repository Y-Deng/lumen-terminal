// Exercise compiled CLIs against an isolated, real OpenCode service. No user account.
import assert from 'node:assert/strict';
import {execFile,spawn} from 'node:child_process';
import {promisify} from 'node:util';
import {readFile,writeFile,mkdir,stat,readdir} from 'node:fs/promises';
import {join} from 'node:path';
import {createHash} from 'node:crypto';
const exec=promisify(execFile);
const exists=p=>stat(p).then(()=>true,()=>false);
const hash=async p=>createHash('sha256').update(await readFile(p)).digest('hex');
export async function configParity({official,skin,fixture,env}) {
  const passed=[];
  const cli=async(bin,args,extra={})=>(await exec(bin,args,{env:{...env,...extra},cwd:fixture,windowsHide:true,timeout:30000,maxBuffer:4*1024*1024})).stdout.trim();
  const baseline=await cli(official,['debug','paths']);
  assert.equal(await cli(skin,['debug','paths']),baseline);
  assert.match(baseline,/opencode\.db/);
  assert.doesNotMatch(baseline,/opencode-lumen/);
  passed.push('Compiled skin and official CLI resolve identical config, auth/data, cache, state and canonical database paths');
  const custom={OPENCODE_CONFIG_DIR:join(fixture,'custom-config'),OPENCODE_DB:join(fixture,'custom.db')};
  await mkdir(custom.OPENCODE_CONFIG_DIR);
  assert.equal(await cli(skin,['debug','paths'],custom),await cli(official,['debug','paths'],custom));
  passed.push('Explicit OPENCODE_CONFIG_DIR and OPENCODE_DB overrides match official CLI');
  const versions={official:await cli(official,['--version']),skin:await cli(skin,['--version'])};
  assert.equal(versions.official,'opencode v2.4.3');
  assert.equal(versions.skin,'opencode v2.4.3-lumen.4');
  const originalConfig=await hash(join(fixture,'config/opencode/opencode.json'));
  const registration=join(fixture,'state/opencode/service.json');
  const child=spawn(official,['serve','--service','--hostname','127.0.0.1','--port','0'],{env,cwd:fixture,windowsHide:true,stdio:'ignore'});
  let launchError;
  child.on('error',error=>{launchError=error});
  try {
    let info;
    const deadline=Date.now()+30000;
    while(Date.now()<deadline){
      if(launchError)throw launchError;
      if(child.exitCode!==null)throw Error('Isolated official service exited before registration');
      info=await readFile(registration,'utf8').then(JSON.parse,()=>undefined);
      if(info)break;
      await new Promise(r=>setTimeout(r,100));
    }
    assert.equal(info?.pid,child.pid,'Official service must own its canonical registration');
    const api=async(bin,args)=>JSON.parse(await cli(bin,['api',...args,'--server',info.url],{OPENCODE_PASSWORD:info.password}));
    const response=await api(official,['post','/api/session','--data',JSON.stringify({location:{directory:fixture}})]);
    const session=response.data??response;
    assert.ok(session.id,'Official API creates a real session');
    const found=await api(skin,['get',`/api/session/${session.id}`]);
    assert.equal((found.data??found).id,session.id);
    passed.push('Official-created session is readable through the skin against the same backend');
    return {
      stop:()=>child.kill(),
      async finish(evidence){
        const now=JSON.parse(await readFile(registration,'utf8'));
        assert.equal(now.id,info.id);
        assert.equal(now.pid,child.pid);
        assert.equal(child.exitCode,null);
        passed.push('Lcode auto-discovers the existing official service despite its presentation version suffix; /exit preserves that service');
        const list=await api(official,['get','/api/session?limit=50&order=desc']);
        const sessions=Array.isArray(list)?list:list.data;
        assert.ok(Array.isArray(sessions));
        const created=sessions.filter(s=>s.id!==session.id);
        let replyFound=false;
        for(const s of created){
          const messages=await api(official,['get',`/api/session/${s.id}/message?limit=30&order=desc`]);
          if(JSON.stringify(messages).includes('LUMEN_REPLY_END'))replyFound=true;
        }
        assert.ok(replyFound,'Official API sees the rich conversation created by Lcode');
        passed.push('Official CLI reads the completed Lcode conversation from the shared service');
        const storage=join(fixture,'state/opencode');
        assert.ok((await readdir(join(storage,'latest/tui'))).some(n=>n.endsWith('.json')));
        assert.equal(await exists(join(storage,'lumen')),false);
        assert.equal(await exists(join(fixture,'data/opencode/opencode-lumen.db')),false);
        assert.equal(await hash(join(fixture,'config/opencode/opencode.json')),originalConfig);
        passed.push('TUI state uses latest/tui; no lumen channel database or preferences are created; provider config stays unchanged');
        const report={passed,versions,officialSha256:await hash(official),skinSha256:await hash(skin),serviceSurvived:true,scope:'Isolated Windows OpenCode 2.4.3; actual CLIs, service, TUI, local model. No real account or arbitrary server-version compatibility claim.'};
        await writeFile(join(evidence,'config-parity.json'),JSON.stringify(report,null,2));
      },
    };
  } catch(error){child.kill();throw error}
}
