-- Exercise the installed worker and the installed parser. Only use temporary files.
local dir=vim.fn.tempname()
vim.fn.mkdir(dir,"p")
vim.env.LUMEN_MEDIA_DIR=dir
local home=assert(vim.env.LUMEN_HOME)
local suffix=vim.fn.has("win32")==1 and ".exe" or ""
local helper=vim.fs.joinpath(home,"bin","lumen-media"..suffix)
local preview=vim.fs.joinpath(home,"bin","lumen-preview"..suffix)
for _,path in ipairs({helper,preview}) do
  assert(vim.fn.executable(path)==1,"Missing or non-executable helper: "..path)
end
local plugin=dofile(vim.fs.joinpath(home,"integrations/nvim/lumen.lua"))
local function check(kind,lines,prose)
  local blocks=plugin.prose_blocks(lines,kind,plugin.scan_lines(lines,kind))
  local hits={}
  for _,b in ipairs(blocks) do
    if b.format=="paragraph" then hits[#hits+1]=b.first end
  end
  assert(vim.deep_equal(hits,prose),vim.inspect(blocks))
end
check("markdown",{"# Heading $x$","普通正文 English","内含 $x^2$ 的段落","~~~lua","print('body')","~~~",
  "![pic](test.png)","| X | Y |","|---|---|","| 1 | 2 |","    code entry","- list item","[docs](url)","$$","x+y","$$"},{2,3})
check("tex",{[[\section{Heading}]],"LaTeX English text",[[A value $\frac{a}{b}$ in text.]],[[% not visible]],
  [[\begin{verbatim}]],"do not render",[[\end{verbatim}]],[[\begin{equation}]],"x+y+abc",[[\end{equation}]]},{2,3})
-- Mix a normal sentence, references, an indented line and a heading in
-- one TeX buffer. A preview must never change the source or math offsets.
local buf=vim.api.nvim_create_buf(false,true)
vim.api.nvim_buf_set_name(buf,dir.."/draft.tex")
local aux=dir.."/draft.aux"
vim.fn.writefile({[[\newlabel{sec:2}{{II}{6}{Page title}{section.2}{}}]],
  [[\newlabel{eq:9.3}{{11b}{8}}]],[[\bibcite{key}{15}]],
  [[\newlabel{bad}{{\input{hidden}}{8}}]],[[\@input{other.aux}]]},aux)
local lines={
  "The two matrix elements share the same spectator momentum.",
  [[With color indices suppressed, the convention of Sec.~\ref{sec:2} gives]],
  [[Its phase space enters once, as in Eq.~\eqref{eq:9.3}.]],
  [[\subsection{Diagrams for $D_q$}\label{sec:7.2}]],
  [[   参见文献~\cite{key,missing}，第~\pageref{sec:2} 页，$x^2$。]],
  [[Unresolved \ref{bad} and \eqref{pending}.]],
  [[\section*[Short]{An \emph{example}}]],
  [=[\begin{figure}[H]]=],
  [[\centering]], [[do not use a whole-line preview]],[[\end{figure}]],
  [[\resizebox{13.89cm}{!}{%]],[[\input{hidden}]],[[\label{alone}]],
  [[\begin{Verbatim}]],[[visible \ref{sec:2}]],[[\end{Verbatim}]],
  [[\begin{comment}]],"do not render",[[\end{comment}]],
  [[Unfinished \ref{key]],[[% markup \ref{key}]],
  [[\(x\) in \textbf{bold}, 10\% and $\frac{a}{b}$.]],
  [[\begin{equation}]],"long + equation",[[\end{equation}]],
  [[\begin{figure}\end{figure}]],"OK",
}
vim.api.nvim_buf_set_lines(buf,0,-1,false,lines)
local originals=plugin.scan_lines(lines,'tex')
local snapshot=vim.deepcopy(originals)
for _,kind in ipairs({"tex","plaintex","markdown"}) do
  local mixed=[[  中文 before $a$ and \(b^2\) after]]
  local spans=plugin.preview_blocks({"Only ordinary text.","只有正文，没有公式。",mixed},kind,buf)
  assert(#spans==2 and spans[1].inline and spans[2].inline,vim.inspect(spans))
  for n,expected in ipairs({"$a$",[[\(b^2\)]]}) do
    local b=spans[n]
    assert(b.first==3 and b.last==3 and mixed:sub(b.start_col,b.end_col)==expected)
  end
end
local local_blocks=plugin.preview_blocks(lines,'tex',buf)
local labels,headings={},0
for _,block in ipairs(local_blocks) do
  assert(block.format~="paragraph","Default preview replaced prose")
  if block.format=="heading" then headings=headings+1 end
  if block.label then labels[block.first]=block.label end
end
assert(headings==2 and vim.deep_equal(labels,{[2]=" II",[3]=" (11b)",[5]=" 6"}),vim.inspect(labels))
local refs=plugin.preview_blocks({
  [=[中文 $\ref{sec:2}$ 和 \eqref{eq:9.3} 以及 $a$、\citep{key}。% \ref{sec:2}]=],
  [[Literal \\ref{sec:2}, \ref{pending}, \cite{key,missing} and \verb|\ref{sec:2}|]],
  [[\subsection{Keep the comment visible} % important]],
  [[\begin{verbatim}]], [[\ref{sec:2}]], [[\end{verbatim}]],
},'tex',buf)
assert(#refs==4 and refs[1].source==[[\ref{sec:2}]] and refs[2].label=="(11b)"
  and refs[3].source=="a" and refs[4].label=="[15]",vim.inspect(refs))
vim.g.lumen_prose=1
assert(plugin.preview_blocks(lines,'tex',buf)[1].format=="paragraph")
vim.b[buf].lumen_prose=false
assert(vim.deep_equal(plugin.preview_blocks(lines,'tex',buf),local_blocks))
vim.g.lumen_prose=nil
vim.b[buf].lumen_prose=nil
local rendered=plugin.prose_blocks(lines,'tex',originals,buf)
local rows={}
for _,b in ipairs(rendered) do
  if b.tex_prose then assert(not rows[b.first]); rows[b.first]=b end
end
assert(vim.deep_equal(snapshot,originals))
assert(vim.deep_equal(lines,vim.api.nvim_buf_get_lines(buf,0,-1,false)))
assert(rows[1].source==lines[1])
assert(rows[2].source:find("Sec. II gives",1,true))
assert(rows[3].source:find("Eq. (11b).",1,true))
assert(rows[4].format=="heading" and vim.deep_equal(vim.json.decode(rows[4].source),{level=2,text="Diagrams for $D_q$"}))
assert(rows[5].source==[[参见文献 [15, missing]，第 6 页，$x^2$。]],rows[5].source)
assert(rows[6].source=="Unresolved [bad] and (pending).")
assert(vim.json.decode(rows[7].source).text=="An example")
assert(rows[23].starts_in_math and rows[23].source==[[\(x\) in **bold**, 10% and $\frac{a}{b}$.]])
assert(rows[28].source=="OK")
assert(vim.tbl_count(rows)==9,vim.inspect(rows))
-- References are text extmarks, with no vector worker or whole-line overlay.
-- Inspect in the real editor to check byte positions after a Chinese prefix.
local api=vim.api
local sentence=[[参见~\eqref{eq:9.3} 和~\cite{key}。]]
vim.env.TERM_PROGRAM="LumenIced"
vim.bo[buf].buftype=""
vim.bo[buf].filetype="tex"
api.nvim_set_current_buf(buf)
api.nvim_buf_set_lines(buf,0,-1,false,{"普通文本",sentence})
local send=api.nvim_ui_send
local emitted=0
api.nvim_ui_send=function(data)
  local payload=data:match("777;lumen;(.-)\7")
  if payload then emitted=emitted+#vim.json.decode(vim.base64.decode(payload)).items end
end
plugin.setup()
local ns=api.nvim_get_namespaces()["lumen.rich"]
local function marks(n)
  local function get() return api.nvim_buf_get_extmarks(buf,ns,0,-1,{details=true}) end
  assert(vim.wait(2000,function() return #get()==n end,10),vim.inspect(get()))
  return get()
end
local initial=marks(2)
assert(initial[1][3]==#"参见" and initial[1][4].virt_text[1][1]==" (11b)")
api.nvim_win_set_cursor(0,{2,#"参见~"});plugin.refresh()
assert(vim.deep_equal(marks(1)[1],initial[2]),"Unrelated citation was rebuilt")
api.nvim_win_set_cursor(0,{2,0});plugin.refresh()
assert(marks(2)[1][4].virt_text[1][1]==" (11b)" and emitted==0)
assert(api.nvim_buf_get_lines(buf,1,2,false)[1]==sentence)
plugin.disable()
api.nvim_ui_send=send
vim.api.nvim_buf_delete(buf,{force=true})
vim.fn.delete(aux)
local run=dofile(vim.fs.joinpath(home,"integrations/nvim/worker.lua"))
local function render()
  local response
  local batch={{format="paragraph",source=vim.json.encode({text=[[正文中文 and $x^2$ with $\frac{1}{z}$]],width=300}),foreground="#ffffff"},
    {source=[[\int_0^1 x\,dx=\frac{1}{2}\tag{7}]],foreground="#ffffff"},
    {format="table",source=vim.json.encode({align={"l","r"},rows={{"A","B"},{"积分","$1/2$"}}}),foreground="#ffffff"},
    {source=[[\input{forbidden}]],foreground="#ffffff"}}
  for row=1,7 do
    local b=rows[row]
    batch[#batch+1]={format=b.format,foreground="#ffffff",
      source=b.format=="heading" and b.source or vim.json.encode({text=b.source,width=320})}
  end
  run({helper,"--math"},{stdin=vim.json.encode(batch),env={LUMEN_MATH_OWNER="123456789abcdef0"}},function(r)response=r end)
  assert(vim.wait(10000,function()return response~=nil end,10))
  local results=assert(vim.json.decode(response.stdout).results,response.stdout)
  for i=1,3 do
    local r=results[i]
    assert(r.vector and r.paths>0 and r.id:match("^asset%-123456789abcdef0V7%w+%.lmp$"),vim.inspect(r))
    local f=assert(io.open(vim.fs.joinpath(dir,r.id),"rb"))
    assert(f:read(8)=="LUMENV01")
    f:close()
  end
  assert(results[4].error and not results[4].id)
  for i=5,#batch do
    assert(results[i].vector and results[i].paths>0 and results[i].id,vim.inspect(results[i]))
  end
  return results
end
local a,b=render(),render()
for i=1,3 do assert(a[i].id~=b[i].id and a[i].width==b[i].width and a[i].height==b[i].height) end
vim.fn.delete(dir,"rf")
print("checked packaged Markdown/LaTeX eligibility, vector worker, cache identities and rejected input")
