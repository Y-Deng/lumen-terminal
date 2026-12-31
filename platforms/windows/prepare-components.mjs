// Each invocation builds into an empty directory. Only pinned downloads and
// package manager caches may be reused. No installed editor or Lumen is read.
import {mkdir,copyFile,readFile,writeFile} from 'node:fs/promises';
import {join,resolve} from 'node:path';
import {execFileSync} from 'node:child_process';
import {root,sha256} from '../../tools/integrity.mjs';
import pins from './build-inputs.json' with {type:'json'};
import {fetchAll} from './download.mjs';

const [work,cache]=process.argv.slice(2,4).map(p=>resolve(p));
const offline=process.argv.includes('--offline');
const local=offline?['--offline']:[];
const run=(bin,args,cwd=root,env=process.env)=>execFileSync(bin,args,{cwd,env,windowsHide:true,stdio:'inherit'});
const node=(file,...args)=>run(process.execPath,[join(root,file),...args]);
const ps=(cmd,vars)=>run('pwsh.exe',['-NoProfile','-NonInteractive','-Command',
  "$ErrorActionPreference='Stop';"+cmd],root,{...process.env,...vars});
await mkdir(work);
await mkdir(cache,{recursive:true});
await fetchAll(cache,Object.values(pins),offline);
const input=k=>join(cache,pins[k].file);
const bun=join(work,'bun-windows-x64');
const src=join(work,'opencode-'+pins.opencode.url.split('/').pop());
const pnpm=join(work,'package/bin/pnpm.cjs');
ps('[IO.Compression.ZipFile]::ExtractToDirectory($env:ARCHIVE,$env:DEST);[IO.Compression.ZipFile]::ExtractToDirectory($env:BUN_ARCHIVE,$env:DEST)',
  {ARCHIVE:input('opencode'),BUN_ARCHIVE:input('bun'),DEST:work});
run('tar.exe',['-xf',input('pnpm'),'-C',work]);
node('tools/prepare-opencode.mjs',src);
const env={...process.env,CI:'true',BUN_INSTALL_CACHE_DIR:join(cache,'bun-cache')};
const pathKey=Object.keys(env).find(k=>k.toUpperCase()==='PATH');
env[pathKey]=bun+';'+env[pathKey];
for (const key of ['BUN_COMPILE_RELEASE','GH_TOKEN','GITHUB_TOKEN','OPENCODE_RELEASE_NOTES']) delete env[key];
if (execFileSync(join(bun,'bun.exe'),['--version'],{encoding:'utf8'}).trim()!=='1.4.4') throw Error('Bun version mismatch');
// Workspace imports are mapped by lumen.tsconfig.json. Avoid privileged
// workspace symlinks, installation scripts and lockfile changes on Windows.
run(process.execPath,[pnpm,'--config.package-manager-strict=false','--config.node-linker=hoisted',
  '--config.inject-workspace-packages=true','--config.package-import-method=copy',
  '--config.symlink=false','--store-dir='+join(cache,'pnpm-store'),'install',
  '--ignore-scripts','--frozen-lockfile',...local],src,env);
run(process.execPath,[join(root,'apps/lumen-rune/build-lcode.mjs'),src,'lumen-rune-local'],root,env);
const cli=join(src,'packages/cli/lumen-rune-local/cli-windows-x64/bin/opencode.exe');
await copyFile(cli,join(work,'opencode.exe'));
node('tools/opencode-notices.mjs',src,join(work,'notices'),cli);
const hash=async f=>sha256(await readFile(join(root,'apps/lumen-rune',f)));
await writeFile(join(work,'overlay.json'),JSON.stringify({
  overlay:await hash('lcode-vector.ts'),builder:await hash('build-lcode.mjs')
}));
node('platforms/windows/prepare-portable-runtime.mjs',join(work,'tools'),cache,...local);
node('platforms/windows/prepare-lazy.mjs',join(work,'editor'),join(cache,'lazy'),...local);
// Portable compiler in our private build folder. No system-wide installation.
ps(String.raw`$p=Start-Process -FilePath $env:INNO -ArgumentList @('/CURRENTUSER','/VERYSILENT','/PORTABLE=1','/SUPPRESSMSGBOXES','/NORESTART',('/DIR="'+$env:DEST+'"')) -WindowStyle Hidden -Wait -PassThru; exit $p.ExitCode`,
  {INNO:input('inno'),DEST:join(work,'compiler')});
await copyFile(input('zh'),join(work,'compiler/ChineseSimplified.isl'));
console.log('Verified external components and built Lcode');
