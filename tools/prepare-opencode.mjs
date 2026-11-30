// Apply the small Lumen presentation patch to the exact audited upstream tree.
import {readFile,writeFile,copyFile} from 'node:fs/promises';
import {resolve,join} from 'node:path';
const upstream=resolve(process.argv[2]??'');
const root=resolve(import.meta.dirname,'..');
const pkg=JSON.parse(await readFile(join(upstream,'packages/tui/package.json'),'utf8'));
if(pkg.name!=='@opencode/tui'||pkg.version!=='2.4.3')throw Error('Expected pinned OpenCode 2.4.3 source');
const file=join(upstream,'packages/tui/src/routes/session/message-parts.tsx');
let text=await readFile(file,'utf8');
if(!text.includes('createLumenMarkdownRenderer')){
  const at=text.indexOf('export function TextPart(');
  if(at<0)throw Error('Upstream TextPart moved');
  let tail=text.slice(at);
  const marker='  const plugins = usePlugin()';
  if(!tail.includes(marker)||!tail.includes('renderBlock={plugins.markdown()}'))throw Error('Upstream Markdown interface changed');
  tail=tail.replace(marker,marker+'\n  const lumen = createLumenMarkdownRenderer(useRenderer(), () => theme.markdown.text, plugins.markdown)');
  tail=tail.replace('renderBlock={plugins.markdown()}','renderBlock={lumen}\n        extensions={lumenEnabled ? ["math"] : undefined}');
  text='import { createLumenMarkdownRenderer, enabled as lumenEnabled } from "../../plugin/lumen-markdown"\n'+text.slice(0,at)+tail;
  await writeFile(file,text);
}
await writeFile(file,(await readFile(file,'utf8')).replace('() => theme.markdown.text, plugins.markdown)', '() => theme.markdown.text, plugins.markdown, () => theme.background.base)'));
await copyFile(join(root,'integrations/opencode/lumen-markdown.ts'),join(upstream,'packages/tui/src/plugin/lumen-markdown.ts'));
await copyFile(join(root,'tests/opencode/lumen-markdown.test.ts'),join(upstream,'packages/tui/test/lumen-markdown.test.ts'));
// Bun on Windows does not finish .end() on a console stream. Only pipes need
// draining here; this runs after the normal upstream scoped cleanup/finalizers.
const entry=join(upstream,'packages/cli/src/index.ts');
const original=await readFile(entry,'utf8');
await writeFile(entry,original.replace('[process.stdout, process.stderr].map((stream)', '[process.stdout, process.stderr].filter((stream) => !stream.isTTY).map((stream)'));
const app=join(upstream,'packages/tui/src/app.tsx');
let appText=await readFile(app,'utf8');
if(!appText.includes('LUMEN_OPENCODE_EXIT_FILE')) {
  const marker='    if (text) process.stdout.write(text + "\\n")';
  if(!appText.includes(marker))throw Error('Upstream TUI epilogue changed');
  appText=appText.replace(marker, marker+'\n    // Signal only normal TUI completion, after scoped UI/session cleanup.\n    if (result.reason === undefined && process.env.LUMEN_OPENCODE_EXIT_FILE)\n      require("node:fs").writeFileSync(process.env.LUMEN_OPENCODE_EXIT_FILE, "normal-tui-exit")');
  await writeFile(app,appText);
}
// End the owned server's stdin lease before the scoped stdout reader is
// interrupted. Bun/Windows can otherwise wait for an open reader indefinitely.
const standalone=join(upstream,'packages/cli/src/services/standalone.ts');
let server=await readFile(standalone,'utf8');
if(!server.includes('// Lumen: close ownership lease')) {
  const marker='    const output = yield* Deferred.await(readyLine)';
  if(!server.includes(marker))throw Error('Upstream standalone ownership changed');
  server=server.replace(marker,'    // Lumen: close ownership lease before cancelling the stdout reader.\n    yield* Effect.addFinalizer(() => Stream.empty.pipe(Stream.run(proc.stdin), Effect.timeoutOption("1 second"), Effect.asVoid))\n'+marker);
  await writeFile(standalone,server);
}
// A skin reuses the canonical service, never restarts it just because the
// presentation build has a suffix. Without a running service keep the owned
// fallback (and its cleanup), using the same database and service environment.
const handler=join(upstream,'packages/cli/src/commands/handlers/default.ts');
let handlerText=await readFile(handler,'utf8');
if(!handlerText.includes('// Lumen: reuse the configured service')){
  const marker='      mismatch: "replace",';
  if(!handlerText.includes(marker))throw Error('Upstream service selection changed');
  handlerText=handlerText.replace(marker,'      // Lumen: reuse the configured service without replacing it.\n      mismatch: process.env.LUMEN_RICH_RENDERER ? "ignore" : "replace",\n      autostart: process.env.LUMEN_RICH_RENDERER ? false : undefined,');
  await writeFile(handler,handlerText);
}
const connection=join(upstream,'packages/cli/src/services/server-connection.ts');
let connectionText=await readFile(connection,'utf8');
if(!connectionText.includes('start({ env: ServiceConfig.processEnv')){
  const marker='if (!endpoint) return { endpoint: yield* start(), standalone: true } satisfies Resolved';
  if(!connectionText.includes(marker))throw Error('Upstream fallback selection changed');
  connectionText=connectionText.replace(marker,'if (!endpoint) return { endpoint: yield* start({ env: ServiceConfig.processEnv((yield* ServiceConfig.read()).env) }), standalone: true } satisfies Resolved');
  await writeFile(connection,connectionText);
}
server=await readFile(standalone,'utf8');
if(!server.includes('readonly env?:')){
  server=server.replace('readonly command?: ReadonlyArray<string>','readonly command?: ReadonlyArray<string>\n  readonly env?: Record<string, string>');
  server=server.replace('env: { OPENCODE_PASSWORD: password }','env: { ...options.env, OPENCODE_PASSWORD: password }');
  await writeFile(standalone,server);
}
for(const name of ['pnpm-lock.yaml','pnpm-workspace.yaml','lumen.tsconfig.json','lumen-adapter.tsconfig.json'])
  await copyFile(join(root,'integrations/opencode/build',name),join(upstream,name));
const build=join(upstream,'packages/cli/script/build.ts');
await writeFile(build,(await readFile(build,'utf8')).replace('tsconfig: "./tsconfig.json"','tsconfig: "../../lumen.tsconfig.json"'));
console.log('Applied Lumen rich-block adapter; retained upstream TUI, input, commands and session engine');
