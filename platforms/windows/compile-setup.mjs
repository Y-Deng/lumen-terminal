import {execFileSync} from 'node:child_process';
import {join,dirname,resolve,basename} from 'node:path';
import {existsSync} from 'node:fs';
import {readFile,mkdir,writeFile} from 'node:fs/promises';
import {digest} from './download.mjs';
import {owner,aliases} from './components.mjs';

const [parts,stage,dest,icon]=process.argv.slice(2).map(p=>resolve(p));
const manifest=JSON.parse(await readFile(join(stage,'manifest.json'),'utf8'));
const version=manifest.version;
if(!/^\d+\.\d+\.\d+-alpha\.\d+$/.test(version))throw Error('Bad version');
const exe=join(dest,'Lumen-Setup-'+version+'-windows-x64.exe');
if (existsSync(exe)||existsSync(exe+'.sha256'))throw Error('Choose a new output folder');
await mkdir(dest,{recursive:true});
const files=['[Files]'],cleanup=['[InstallDelete]'],uninstall=[];
const optionalDirs=new Set();
const entries={...manifest.files,'manifest.json':await digest(join(stage,'manifest.json'))};
for(const rel of Object.keys(entries).sort()) {
  const component=owner(rel);
  const name=rel.replaceAll('/','\\');
  const input=join(stage,aliases.includes(rel)?'bin/lumen-preview.exe':name);
  if(await digest(input)!==entries[rel])throw Error('Changed file '+rel);
  const dir=dirname(name)==='.'?'':'\\'+dirname(name);
  const optional=component==='yazi'||component==='lcode';
  files.push('Source: "'+input+'"; DestDir: "{app}'+dir+'"; DestName: "'+basename(name)+'"; Components: '+component+'; Flags: ignoreversion'+(optional?' uninsneveruninstall':''));
  // Only literal component files from our inventory. Never remove a whole
  // directory, editor state, database, project, or anything under user profiles.
  if(optional){
    const item='Type: files; Name: "{app}\\'+name+'"; Check: MatchesPayload(\''+name.replaceAll("'","''")+'\',\''+entries[rel]+'\')';
    cleanup.push(item+'; Components: not '+component);
    for(let dir=dirname(name);dir!=='.';dir=dirname(dir))optionalDirs.add(dir);
    // UninstallDelete would register the decision before the first install
    // has laid down its files. Evaluate the digest at uninstall time instead.
    uninstall.push("    RemoveOwnedFile('"+name.replaceAll("'","''")+"','"+entries[rel]+"');");
  }
}
const build=join(parts,'setup');
await mkdir(build);
await writeFile(join(build,'inventory.iss'),'\ufeff'+[...files,...cleanup].join('\r\n')+'\r\n');
await writeFile(join(build,'uninstall.iss'),'\ufeff'+uninstall.join('\r\n')+'\r\n');
// Children precede their parents. A nonempty or redirected directory survives.
const dirs=[...optionalDirs].sort((a,b)=>b.length-a.length)
  .map(dir=>"  RemoveEmptyOwnedDir('"+dir.replaceAll("'","''")+"');");
await writeFile(join(build,'empty-dirs.iss'),'\ufeff'+dirs.join('\r\n')+'\r\n');
const script=join(build,'setup.iss');
await writeFile(script,'\ufeff'+await readFile(join(import.meta.dirname,'setup.iss'),'utf8'));
const compiler=join(parts,'compiler');
execFileSync(join(compiler,'ISCC.exe'),['/Qp','/DVersion='+version,'/DOut='+dest,'/DIcon='+icon,
  '/DChinese='+join(compiler,'ChineseSimplified.isl'),script],{windowsHide:true,stdio:'inherit'});
const sha=await digest(exe);
await writeFile(exe+'.sha256',sha+'  '+basename(exe)+'\n',{flag:'wx'});
console.log({exe,sha});
