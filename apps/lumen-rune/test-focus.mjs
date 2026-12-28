// Real isolated LazyVim, with only the missing headless UI transport intercepted.
// node apps/lumen-rune/test-focus.mjs <runtime> <new output directory>
import {spawnSync} from 'node:child_process';
import {readFile,writeFile,mkdir,copyFile} from 'node:fs/promises';
import {resolve,join} from 'node:path';
import {fileURLToPath} from 'node:url';
import assert from 'node:assert/strict';

const [runtime,root]=process.argv.slice(2).map(p=>resolve(p));
if(!root)throw Error('Expected a runtime and a new output directory');
await mkdir(root);
for(const dir of ['tmp','local','media'])await mkdir(join(root,dir));
const source=p=>fileURLToPath(new URL('../../'+p,import.meta.url));
await copyFile(source('assets/icons/lumen.png'),join(root,'sample.png'));
await copyFile(source('tests/neovim/nvim_rune_focus.lua'),join(root,'check.lua'));
const rich='Text **BOLD** then *ITALIC* and ~~STRIKE~~ and `CODE` and [LINK](url.md).';
const markdown=[
  'Plain text before any markup.',
  rich,
  '中文前缀 **中文** __STRONG__ _EM_ ***BOTH*** &amp; end.',
  '中文 **OUTER *inner* end** after [**nested** label](path.md) tail.',
  'Open <font color="red">RED</font> and <span style="color: #68cbff">BLUE</span> end.',
  String.raw`Here \textcolor[RGB]{255,128,0}{AMBER} meets \textbf{TEX} and \textit{ITALIC}.`,
  '`**literal** $x$ <font color="red">text</font>` done.',
  '中文 **SAME** text with $x+1$ then *AFTER* plus $y+2$.',
  '# **TITLE** $z$',
  '',
  '| Name | Value |','| --- | --- |','| **CELL** | 30 |',
  '',
  '$$','v^2','$$','',
  '![plot](sample.png)','',
  '```markdown','**LITERAL** $b$','```','',
  'Ordinary text after all previews.',
  '',
  String.raw`Here \textcolor[HTML]{11aaff}{BLUE **inner** $z$} and *end*.`,
].join('\n')+'\n';
const tex=String.raw`Plain text in TeX.
This \textbf{BOLD} then \textit{ITALIC} then \emph{EMPH}.
Some \textcolor{red}{RED} and {\color{blue}BLUE}.
中文前缀 \textcolor[HTML]{ffaa11}{AMBER} \textcolor[RGB]{0,128,255}{SKY} \textcolor[rgb]{.5,1,0}{LEAF}.
See Eq.~\eqref{eq:n} next to \textit{WORD} and $p^2$.
\section{TITLE $u$}
\begin{tabular}{lr}
Name & Value \\
CELL & 30 \\
\end{tabular}
\begin{equation}
{\color{red}v} + \textcolor[RGB]{25,150,255}{v^2}
\end{equation}
\begin{figure}
\includegraphics{sample.png}
\caption{CAPTION}
\end{figure}
Ordinary \textbf{OUTER \textit{INNER} end} after.
Literal \verb|\textbf{CODE} $i$| and \textit{REAL} % \textbf{COMMENT}
\begin{verbatim}
\textcolor{red}{RAW} and $z$
\end{verbatim}
Unsupported \textcolor{not-a-name}{raw} and \textbf{open.
Here \textcolor{orange}{AMBER $a$} and {\color{blue}BLUE $b$} and $c$.
中文 test $u+1$ see~\eqref{eq:n} and $v+2$ end.
重复 repeat $d^2$ then $d^2$ end.
`;
const cases={
  'plain.md':['Ordinary text.',rich,'More text.',''].join('\n'),
  'mixed.md':markdown,
  'mixed.tex':tex,
};
await writeFile(join(root,'mixed.aux'),String.raw`\newlabel{eq:n}{{7}{11}}`+'\n');
const env={...process.env,LUMEN_HOME:runtime,LUMEN_NVIM_STATE:join(root,'editor'),
  TEMP:join(root,'tmp'),TMP:join(root,'tmp'),LOCALAPPDATA:join(root,'local'),
  LUMEN_MEDIA_DIR:join(root,'media'),TERM:'xterm-256color',COLORTERM:'truecolor'};
delete env.LUMEN_RASTER_ONLY;
for(const [name,text] of Object.entries(cases)){
  const path=join(root,name);
  await writeFile(path,text);
  const r=spawnSync(join(runtime,'bin',process.platform==='win32'?'nvim.exe':'nvim'),['--headless','-i','NONE','-n','-c',"lua dofile('check.lua')",'--',name],
    {env:{...env,LUMEN_FOCUS_CASE:name},cwd:root,encoding:'utf8',windowsHide:true,timeout:45000});
  if(r.error)throw r.error;
  if(r.status!==0)throw Error((await readFile(join(root,'failure.txt'),'utf8').catch(()=>null))??r.stderr);
  assert.equal(await readFile(path,'utf8'),text);
  const report=JSON.parse(await readFile(path+'.json','utf8'));
  assert.ok(report.length>0);
  console.log(name,report.length,'checks passed, source unchanged');
}
