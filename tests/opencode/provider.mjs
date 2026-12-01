// Local deterministic model fixture. No external model/account/credentials.
import http from 'node:http';
import {readFile,appendFile} from 'node:fs/promises';
const [port,log,source]=process.argv.slice(2);
const reply=await readFile(source??new URL('../../examples/opencode-preview.md',import.meta.url),'utf8');
const server=http.createServer(async(req,res)=>{
  if(req.url!=='/v1/chat/completions'){res.writeHead(404);res.end();return;}
  let bytes='';for await(const chunk of req){bytes+=chunk;if(bytes.length>2*1024*1024){res.writeHead(413);res.end();return;}}
  let data;try{data=JSON.parse(bytes)}catch{res.writeHead(400);res.end();return;}
  const user=data.messages?.filter(m=>m.role==='user').at(-1);
  const slow=JSON.stringify(user??{}).includes('__LUMEN_SLOW__');
  await appendFile(log,JSON.stringify({event:'request',stream:data.stream===true,slow,authorized:req.headers.authorization==='Bearer local-fixture-only',user})+'\n');
  if(!data.stream){res.setHeader('Content-Type','application/json');res.end(JSON.stringify({id:'fixture',object:'chat.completion',model:'fixture',choices:[{index:0,message:{role:'assistant',content:reply},finish_reason:'stop'}],usage:{prompt_tokens:12,completion_tokens:30,total_tokens:42}}));return;}
  res.writeHead(200,{'Content-Type':'text/event-stream','Cache-Control':'no-cache'});
  let ended=false;res.on('close',()=>{ended=true});
  for(let n=0;n<reply.length;n+=24){
    if(ended){await appendFile(log,JSON.stringify({event:'cancelled',slow})+'\n');return;}
    res.write('data: '+JSON.stringify({id:'fixture',object:'chat.completion.chunk',created:1,model:'fixture',choices:[{index:0,delta:{content:reply.slice(n,n+24)},finish_reason:null}]})+'\n\n');
    await new Promise(r=>setTimeout(r,slow?300:80));
  }
  res.write('data: '+JSON.stringify({id:'fixture',object:'chat.completion.chunk',created:1,model:'fixture',choices:[{index:0,delta:{},finish_reason:'stop'}],usage:{prompt_tokens:12,completion_tokens:30,total_tokens:42}})+'\n\n');
  res.end('data: [DONE]\n\n');await appendFile(log,JSON.stringify({event:'complete',slow})+'\n');
}).listen(Number(port),'127.0.0.1',()=>console.log('Fixture provider ready '+server.address().port));
