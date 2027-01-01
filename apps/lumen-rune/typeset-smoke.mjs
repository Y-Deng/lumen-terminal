// Offline Windows smoke test. Use actual TUI clients and a loopback fixture.
import {spawn} from 'node:child_process';
import {readFile,writeFile,mkdir} from 'node:fs/promises';
import {resolve,join} from 'node:path';
import {once} from 'node:events';
import {fileURLToPath} from 'node:url';
const focus=process.argv.includes('--focus');
const tabs=process.argv.includes('--interactions-tabs');
const pi=process.argv.includes('--pi');
const interactions=pi || tabs || process.argv.includes('--interactions');
const pdf=process.argv.includes('--pdf');
const editorOnly=pdf || focus || process.argv.includes('--editor-only');
const [runtime,evidence,host]=process.argv.slice(2).filter(p=>!['--editor-only','--focus','--pdf','--interactions','--interactions-tabs','--pi'].includes(p)).map(p=>resolve(p));
if(!evidence)throw Error('Pass runtime directory, new results directory and optional test host');
const exe=join(host??runtime,"Lumen-Rune.exe");
await mkdir(evidence);
if(pdf){
  const bytes=await readFile(new URL('../../crates/lumen-media/tests/preview.pdf.b64',import.meta.url),'utf8');
  await writeFile(join(evidence,'preview.pdf'),Buffer.from(bytes.trim(),'base64'),{flag:'wx'});
}
const service=join(evidence,"offline");
await mkdir(join(service,'config/opencode'),{recursive:true});
for(const name of ['data','cache','state','temp'])await mkdir(join(service,name));
const reply=join(evidence,'fixture.md');
const tex=focus?String.raw`Plain text stays on the original grid. 普通正文保留原样。
The terms $J=1$ and \textcolor[HTML]{67DAFC}{a blue $z^2$} appear on the same line.
\textbf{Bold} and \textit{Italic} and \emph{Emphasis} with Eq.~\eqref{eq:9.3}.
\textcolor{orange}{Orange text} and \textit{Italic} and {\color[HTML]{60CDFF}Blue text}.
中文示例，\textbf{粗体}、\textit{斜体}和\textcolor[RGB]{255,168,86}{橙色文字}。

\subsection{Source and preview}
Move the cursor between adjacent commands, including the delimiters.
  行内公式 $\color{orange}x^2$，$\textcolor[rgb]{0.5,0.8,1}{y^2}$，还有 $z^2$。

\begin{equation}
   a^2 + {\color{orange}b^2} = \textcolor[HTML]{60CDFF}{c^2}
\end{equation}
\begin{tabular}{lr}
Term & Amount \\
One & 1 \\
\end{tabular}
`:String.raw`Integrating over the spectator phase space gives the on-shell delta function.
Consider a color-octet, $J=1$ pair fragmenting into a $\phi$ meson and a spectator.
With color indices suppressed, the Fourier convention of Sec.~\ref{sec:2} gives
The two matrix elements share the same spectator momentum and polarization.
Its phase space therefore enters only once, as in Eq.~\eqref{eq:9.3}.

\subsection{The two fragmentation diagrams}\label{sec:7.2}
The two possible orderings of the meson and spectator vertices give the following diagrams.
  缩进的一行也有公式 $x^2$，见图~\ref{fig:demo} 及文献~\cite{paper}。
References with no number yet keep their keys, as in Eq.~\eqref{eq:pending}.

正文中保留 $D_q(z)$ 和 $\frac{z_1-z_2}{z_1+z_2}$ 的 LaTeX 写法。

\begin{equation}
\begin{aligned}
\bra{\psi}\slashed{p}\ket{\phi} &= \Tr\left[\gamma^\mu \rho\right]p_\mu\\
\norm{\psi}^2 &= \abs{\braket{\psi|\phi}}^2
\end{aligned}\tag{7}
\end{equation}

\begin{tabular}{lc}
Name & Value \\
Mass & $\norm{\bm{p}}^2+m^2$ \\
\end{tabular}
`
await writeFile(join(evidence,'fixture.tex'),tex);
await writeFile(join(evidence,'fixture.aux'),String.raw`\newlabel{sec:2}{{2}{3}{Definitions}{section.2}{}}
\newlabel{eq:9.3}{{9.3}{17}}
\newlabel{fig:demo}{{4}{22}}
\bibcite{paper}{12}
`);
await writeFile(reply,focus?[
  '# 局部预览 · Markdown',
  '把光标移入下面的标记，再移回普通文字。',
  '',
  '**Bold 粗体** and *Italic 斜体* and ~~Strike~~ and `inline code` and [Link](fixture.tex) with $x^2$.',
  '',
  '__Strong__ and _Emphasis_ with <span style="color:#ff8266">珊瑚红</span> and <font color="#68cbff">浅蓝色</font>.',
  '',
  '嵌套标记 **外层粗体 *内层斜体* 继续粗体**，普通文字不受影响。',
  '',
  String.raw`同一行的 $a^2+{\color{orange}b^2}$ 和 $y=\textcolor[HTML]{40C8F0}{2x}$ 可独立编辑。`,
  '',
  '$$x^2+y^2=z^2$$',
  '',
  '| Name | Value |','|---|---|','| Item | 7 |',
].join('\n')+'\n':String.raw`# Typst · 矢量排版  $E=mc^2$

一段中文正文，包含 English words 和标点。保留 LaTeX 输入习惯。
行内公式 $f_b=c_b+a_b\ell+b_b S+d_b X$，分式 $\frac{a+b}{1+z^2}$ 与正文共享基线。

$$
\bra{\psi}\slashed{p}\ket{\phi} = \sum_{k=1}^{N}\frac{a_k}{n+k}\quad\norm{\psi}=1
$$

| Channel | Observable | Value |
| --- | --- | --- |
| Electron | $E^2$ | 10.58 |
| 积分 | $\frac{1}{3}$ | 0.333 |

正文结束。`);
const source='First line\nSecond line\nABCDSELECTION_BODY\nLast line\n';
if(interactions){
  if(editorOnly || process.platform!=='win32')throw Error('Run --interactions by itself on Windows');
  await mkdir(join(evidence,'edit'));
  await mkdir(join(evidence,'chat'));
  await writeFile(join(evidence,'.lumen-root'),'');
  await writeFile(join(evidence,'edit/report.md'),source);
  const lines=Array.from({length:30},(_,i)=>'LUMEN_NAV_'+String(i).padStart(2,'0'));
  if(pi){
    await writeFile(join(evidence,'figure.png'),await readFile(new URL('../../assets/icons/lumen.png',import.meta.url)));
    lines.splice(13,0,'![Lumen](figure.png)');
  }
  lines.push('中文分式 $\\frac{a}{b}$ 保留在行内。','| Label | Value |\n| --- | --- |\n| LUMEN_ROW | 3.14159 |');
  await writeFile(reply,lines.join('\n\n')+'\n\nLUMEN_NAV_TARGET `edit/report.md:3:5`\n\nLUMEN_NAV_END\n');
}
const provider=editorOnly ? null : spawn(process.execPath,[fileURLToPath(new URL('../../tests/opencode/provider.mjs',import.meta.url)),'0',join(service,'provider.jsonl'),reply],{windowsHide:true,stdio:['ignore','pipe','pipe']});
let app,visibility;
try {
  if (provider) {
    const port=await new Promise((resolve,reject)=>{
      const timer=setTimeout(()=>reject(Error('Provider startup timed out')),10000);
      provider.once('error',reject);
      provider.stdout.on('data',chunk=>{const match=chunk.toString().match(/ready (\d+)/);if(match){clearTimeout(timer);resolve(Number(match[1]))}});
    });
    await writeFile(join(service,'config/opencode/opencode.json'),JSON.stringify({model:'lumen-fixture/fixture',update:'disable',share:'disabled',snapshots:false,lsp:false,formatter:false,providers:{'lumen-fixture':{name:'Local fixture',env:['LUMEN_FIXTURE_KEY'],package:'@opencode/ai/providers/openai-compatible',settings:{baseURL:`http://127.0.0.1:${port}/v1`,encoding:'none'},models:{fixture:{name:'Fixture',limit:{context:32000,output:4000}}}}}},null,2));
    if(pi) {
      await writeFile(join(service,'models.json'), JSON.stringify({providers:{'lumen-fixture':{
        baseUrl:'http://127.0.0.1:'+port+'/v1',api:'openai-completions',apiKey:'local-fixture-only',
        models:[{id:'fixture',name:'Fixture',contextWindow:32000,maxTokens:4000}]}}}));
    }
    // Put the fixture credential only in service.env to exercise saved environment inheritance.
    await writeFile(join(service,'config/opencode/service.json'),JSON.stringify({env:{LUMEN_FIXTURE_KEY:'local-fixture-only'}}));
  }
  const env={...process.env,LUMEN_LCODE_FIXTURE:service,XDG_CONFIG_HOME:join(service,'config'),XDG_DATA_HOME:join(service,'data'),XDG_CACHE_HOME:join(service,'cache'),XDG_STATE_HOME:join(service,'state'),TEMP:join(service,'temp'),TMP:join(service,'temp'),NO_PROXY:'localhost,127.0.0.1',OPENCODE_DISABLE_MODELS_FETCH:'1',OPENCODE_DISABLE_CLAUDE_CODE:'1'};
  delete env.LUMEN_RUNE_PI_PROBE;
  if(pi) Object.assign(env,{PI_CODING_AGENT_DIR:service,PI_OFFLINE:'1',LUMEN_RUNE_PI_PROBE:'1'});
  if (editorOnly) env.LUMEN_RUNE_EDITOR_ONLY='1';
  else delete env.LUMEN_RUNE_EDITOR_ONLY;
  for(const key of ['OPENCODE_CONFIG','OPENCODE_CONFIG_DIR','OPENCODE_CONFIG_CONTENT','OPENCODE_DB','OPENCODE_TUI_CHANNEL','OPENCODE_PASSWORD','OPENCODE_SERVER_PASSWORD','LUMEN_FIXTURE_KEY'])delete env[key];
  Object.assign(env,{LUMEN_RUNE_TYPESET_PROBE:'1',OPENCODE_TEST_HOME:service,OPENCODE_DISABLE_AUTOUPDATE:'1',OPENCODE_DISABLE_DEFAULT_PLUGINS:'1'});
  if(interactions)env.LUMEN_RUNE_INTERACTIONS=tabs?'tabs':'float';
  else delete env.LUMEN_RUNE_INTERACTIONS;
  if(host && !interactions)env.LUMEN_RUNE_LEGACY_PROBE="1";
  const original=(await readFile(reply)).toString();
  app=spawn(exe,['--runtime-dir',runtime,'--test-session','--cwd',evidence,'--probe'],{cwd:evidence,stdio:['ignore','inherit','inherit'],env});
  // Keep the same test surface drawable when a static scene has no damage.
  // Only this test child is targeted. No focus or display-setting changes.
  if(process.platform==='win32'){
    visibility=spawn('pwsh',['-NoProfile','-NonInteractive','-WindowStyle','Hidden','-File',
      fileURLToPath(new URL('./probe-visible.ps1',import.meta.url)),String(app.pid)],
      {windowsHide:true,stdio:['ignore','ignore','inherit']})
  }
  const timeout=setTimeout(()=>app.kill(),95000);
  let status;
  try{ [status]=await once(app,'exit'); }finally{clearTimeout(timeout)}
  if(status!==0)throw Error('GUI probe failed '+status);
  const failure=await readFile(join(evidence,'failure.txt'),'utf8').catch(()=>null)
  if(failure)throw Error(failure.split('\n')[0])
  if((await readFile(reply)).toString()!==original)throw Error('Source changed');
  if(await readFile(join(evidence,'fixture.tex'),'utf8')!==tex)throw Error('TeX source changed');
  console.log(await readFile(join(evidence,'returned.txt'),'utf8'));
  if(interactions){
    const log=(await readFile(join(service,'provider.jsonl'),'utf8')).trim().split('\n').map(line=>JSON.parse(line));
    // A title-generation request can accompany the chat request.
    if(!log.some(e=>e.event==='complete') || !log.some(e=>e.user?.content==='LUMEN_RICH_ACCEPTANCE' ||
          (pi && e.authorized && e.user?.content?.some?.(part=>part.text==='LUMEN_RICH_ACCEPTANCE')))
        || /SELECTION_BODY|KEEP_DRAFT/.test(JSON.stringify(log)))
      throw Error('Expected a completed reply and no automatically submitted draft');
    if(await readFile(join(evidence,'edit/report.md'),'utf8')!==source)throw Error('Editor source changed');
    console.log(await readFile(join(evidence,'interactions.json'),'utf8'));
  } else {
    if(pdf){
      const pages=await Promise.all([1,2].map(n=>readFile(join(evidence,'pdf-'+n+'.png'))));
      if(pages.some(p=>p.length<8 || p.toString('ascii',1,4)!=='PNG') || pages[0].equals(pages[1]))
        throw Error('Missing or identical PDF page captures');
      console.log('PDF pages 1 and 2 captured with viewer overlays, PageDown and clean exit');
    }
    const a=JSON.parse(await readFile(join(evidence,'nvim-layout.json')));
    const c=JSON.parse(await readFile(join(evidence,'latex-layout.json')));
    console.log({a,c});
    if(!env.LUMEN_RASTER_ONLY && !host) {
      const mdMixed=Number(await readFile(join(evidence,'md-mixed.txt'),'utf8'));
      const [insert,mixed,formula,restored,split,wrapped]=await Promise.all(
        ['insert','mixed','formula','restored','split','wrapped'].map(async name=>
          Number(await readFile(join(evidence,'tex-'+name+'.txt'),'utf8'))));
      console.log({mdMixed,insert,mixed,formula,restored,split,wrapped});
      // Each file has one heading, display equation and table. Focus adds
      // a third Markdown inline formula next to bold text. TeX has five.
      const markdownVectors=3+(focus?3:2);
      if(a.vectors!==markdownVectors || mdMixed!==a.vectors || c.vectors!==8 || insert!==c.vectors ||
          mixed!==c.vectors || formula!==c.vectors-1 || restored!==c.vectors ||
          split!==2*restored || wrapped!==2*restored)
        throw Error('Expected stable text and independent math previews across edits and splits');
    }
    if (provider) {
      const b=JSON.parse(await readFile(join(evidence,'lcode-layout.json')));
      const events=(await readFile(join(service,'provider.jsonl'),'utf8')).trim().split('\n').map(line=>JSON.parse(line));
      if(!events.some(e=>e.event==='complete'))throw Error("Fixture did not complete");
      console.log({b});
      if(!env.LUMEN_RASTER_ONLY && !host && (b.regions<4 || b.markers<10))
        throw Error('Expected native vectors in Lcode');
    }
  }
} finally {visibility?.kill();provider?.kill()}
