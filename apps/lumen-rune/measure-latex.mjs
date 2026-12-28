// Exercise the packaged Neovim protocol, including mixed success/failure batches.
import {execFileSync} from 'node:child_process'
import {mkdirSync,readFileSync,writeFileSync} from 'node:fs'
import {join,resolve} from 'node:path'
const [binary,target,mode]=process.argv.slice(2)
const dir=resolve(binary), root=resolve(target)
mkdirSync(root)
const env={...process.env,LUMEN_HOME:dir,LUMEN_MATH_OWNER:"bede001122334455",LUMEN_MEDIA_DIR:root}
delete env.LUMEN_RASTER_ONLY
const inputs=String.raw`\frac{z_1-z_2}{z}\quad \zeta=2\frac{R^-}{P_h^-}\tag{1}
\int_0^1 \mathrm{d}x\,x^2 = \frac{1}{3}\tag{\text{A.1}}
\begin{aligned} F(x)&=\int_0^1 dz\,D(z)\\&=\sum_{i=1}^n a_i \end{aligned}
\begin{split} x &= a+b \\ & = c+d \end{split}
\begin{gathered}x=a+b\\y=c+d\end{gathered}
\begin{align*}a&=b\\c&=d\end{align*}
\begin{multline}a+b+c\\+d+e=f\end{multline}
P(x)=\begin{cases} x^2 & x>0\\ 0 & x\leq 0 \end{cases}
\begin{pmatrix}a&b\\c&d\end{pmatrix}^{-1}
\left(\begin{array}{cc}a&b\\c&d\end{array}\right)
\sum_{\substack{i<j\\ j<n}} a_{ij}
\frac{\bm{p}_T\cdot\bm{k}_T}{M_h^2}
\left\lvert\boldsymbol{R}_{T}\times \boldsymbol{P}_h\right\rvert
\left\lVert x\right\rVert_2
\slashed{p}+m
\not{p}+m
\operatorname{Tr}\left[\gamma^\mu \gamma^\nu\right]=4g^{\mu\nu}
\operatorname*{arg\,max}_{\theta} p(x\mid\theta)
\mathbb{R}^n\to\mathcal{H}
\bra{\psi}A\ket{\phi}
\braket{\psi|\phi}
\norm{x}^2=\abs{x}^2
\mathrm{d}\sigma=\sum_q e_q^2\,D_1^q\label{eq:dsigma}
\begin{aligned} a &= b \nonumber \\ &= c \notag \end{aligned}
\boxed{\frac{1}{2}\left(1+\cos^2\theta\right)}\tag{2}
\overline{\boldsymbol{R}}_T\equiv\widehat{n}\times\vec{p}
\Bigl[\frac{a}{b}\Bigr]^2
\overset{n\to\infty}{\longrightarrow}\quad\underset{z}{\min}\,f(z)
\text{截面}\quad \sigma=\sigma_0
\sqrt[3]{x}+\dfrac{a}{b}+\tfrac{c}{d}+\binom{n}{k}
\textcolor{red}{x^2}+\textcolor{blue}{y^2}
{\color{orange}x}+\color{blue}y
\color{red}{x}
\textcolor[HTML]{19A7F0}{\frac{a}{b}}
\textcolor[RGB]{128, 45, 213}{x}+\color[rgb]{0.2, 0.6, 1}z
\textcolor{#cef}{a}+\textcolor{#a1bc23}{b}
\mathscr{L}=\bar{\psi}(i\gamma^\mu\partial_\mu-m)\psi
\begin{equation*}\sum_{i=1}^n i=\frac{n(n+1)}2\end{equation*}
\mathop{\mathrm{lim}}\limits_{n\to\infty}a_n
\begin{aligned} H^{(0),\lambda\lambda'}_{8,II'} &= \widetilde{\mathcal C}^{[8]}_{\beta\alpha,\delta\gamma}\left(\sum_A t^A_{\alpha\beta}\, t^A_{\gamma\delta}\right)\\ &\quad\times\int \mathrm{d}\Omega\,\operatorname{Tr}\left[\Gamma^\mu(\kappa,\bar\kappa,p)\right]\end{aligned}
\left\{\begin{array}{cc} x^2 & x\geq 0\\ -x & x<0 \end{array}\right.
\Tr\left[(\slashed{p}+m)\gamma^\mu\right]=4p^\mu
\Braket{\psi|\hat{H}|\phi}
\abs{\frac{\norm{\bm{p}}}{\norm{\bm{k}}}}^2
\mathbbm{1}\otimes\mathds{R}
\rank(M)=2,\quad \diag(a,b,c)
\overbracket{a+b}^{M}\underbracket{x+y}_{N}
A\xleftrightarrow{\alpha}B
\overleftrightarrow{AB} = \overrightarrow{AB}+\overleftarrow{AB}
\begin{gather*}\norm{x}^2=x^\dagger x\\ \abs{a}^2=a^*a\end{gather*}
A\mathrel{\sim} B\mathbin{\star}C+\mathord{X}
\left.\frac{\mathrm{d}f}{\mathrm{d}x}\right\rvert_{x=0}
\begin{bmatrix}1&\frac{1}{2}\\\sqrt{2}&0\end{bmatrix}
\sum_{q,\bar{q}} e_q^2\left[D_q^{\pi\pi}(z_1,z_2)+D_{\bar{q}}^{\pi\pi}(z_1,z_2)\right]
\begin{aligned} \bra{\psi}\slashed{p}\ket{\phi}&=\Tr\left[\gamma^\mu\rho\right]p_\mu\\ \norm{\psi}^2&=\abs{\braket{\psi|\phi}}^2 \end{aligned}\tag{7}`.split(/\r?\n/)
const rejected=String.raw`\frac{a}{
\input{not-allowed}
\newcommand{\a}{b}
x\tag{1}\tag{2}
#eval("1")
\unknownlumencommand{x}
\color{missing-color}x
\color[RGB]{999,0,1}x
\textcolor{#99gggg}{x}
\textcolor[rgb]{1,0,0,1}{x}
\norm{\frac{a}{b}
\norm{\input{bad}}`.split(/\r?\n/)
const batch=[...inputs,...rejected].map(source=>({source,format:"math",compact:false,foreground:"#e0e0e0",font:"Microsoft YaHei UI"}))
const results=[]
for(let offset=0;offset<batch.length;offset+=64){
  const part=batch.slice(offset,offset+64)
  const out=JSON.parse(execFileSync(join(dir,'bin/lumen-preview.exe'),['--math'],{input:JSON.stringify(part)+'\n',env,windowsHide:true}))
  if(!Array.isArray(out.results)||out.results.length!==part.length)throw Error(out.error??'short batch')
  results.push(...out.results)
}
let passed=0
const rows=results.map((r,i)=>{
  if(i>=inputs.length){
    if(r.id||!r.error)throw Error('accepted bad input '+i)
  }else if(r.vector && r.id && r.width>0 && r.height>0 && r.paths>0 && Number.isFinite(r.baseline)){
    const file=readFileSync(join(root,r.id))
    if(file.length!==r.bytes||file.toString('ascii',0,8)!=='LUMENV01')throw Error('bad vector asset '+i)
    passed++
  }else console.log(i+1,batch[i].source,r.error||'raster fallback')
  return {source:batch[i].source,...r}
})
console.log({passed,total:inputs.length,rejected:rejected.length})
writeFileSync(join(root,'latex.json'),JSON.stringify({passed,total:inputs.length,rejected:rejected.length,rows},null,2))
if(mode!=='--baseline'&&passed!==inputs.length)process.exitCode=1
