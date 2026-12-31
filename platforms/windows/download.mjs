import {createHash,randomUUID} from 'node:crypto';
import {createReadStream} from 'node:fs';
import {mkdir,stat,rename,unlink} from 'node:fs/promises';
import {dirname,join} from 'node:path';
import {promisify} from 'node:util';
import {execFile} from 'node:child_process';

export async function digest(path) {
  const h=createHash('sha256');
  for await (const chunk of createReadStream(path)) h.update(chunk);
  return h.digest('hex');
}

// Trust only a lockfile hash, even on cache hits. A failed transfer cannot
// replace a good file or leave partial input in the cache.
export async function acquire(cache, pin, offline=false) {
  if (!/^https:\/\//.test(pin.url) || !/^[a-f0-9]{64}$/.test(pin.sha256) ||
      !pin.file.split('/').every(s=>/^[\w@.-]+$/.test(s) && !['.','..'].includes(s)))
    throw Error('Invalid pinned download '+pin.file);
  const path=join(cache,pin.file);
  if (await stat(path).catch(e=>{if(e.code!=='ENOENT')throw e;})) {
    if (await digest(path)!==pin.sha256) throw Error('Cache hash mismatch: '+path);
    return path;
  }
  if (offline) throw Error('Missing offline input: '+pin.file);
  await mkdir(dirname(path),{recursive:true});
  const part=path+'.'+randomUUID()+'.part';
  try {
    await promisify(execFile)('curl.exe',['-q','--proto','=https','--proto-redir','=https',
      '-fsSL','--retry','3','--connect-timeout','20','--max-time','360','-o',part,pin.url],
      {windowsHide:true});
    if (await digest(part)!==pin.sha256) throw Error('Download hash mismatch: '+pin.file);
    await rename(part,path);
    return path;
  } finally {
    await unlink(part).catch(e=>{if(e.code!=='ENOENT')throw e;});
  }
}

export async function fetchAll(cache,pins,offline) {
  const pending=pins.entries(), files=[];
  await Promise.all(Array.from({length:4},async()=>{
    for (const [i,pin] of pending) files[i]=await acquire(cache,pin,offline);
  }));
  return files;
}
