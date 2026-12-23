-- Exercise the installed worker and the installed parser. Only use temporary files.
local dir=vim.fn.tempname()
vim.fn.mkdir(dir,"p")
vim.env.LUMEN_MEDIA_DIR=dir
local home=assert(vim.env.LUMEN_HOME)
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
local run=dofile(vim.fs.joinpath(home,"integrations/nvim/worker.lua"))
local function render()
  local response
  local batch={{format="paragraph",source=vim.json.encode({text=[[正文中文 and $x^2$ with $\frac{1}{z}$]],width=300}),foreground="#ffffff"},
    {source=[[\int_0^1 x\,dx=\frac{1}{2}\tag{7}]],foreground="#ffffff"},
    {format="table",source=vim.json.encode({align={"l","r"},rows={{"A","B"},{"积分","$1/2$"}}}),foreground="#ffffff"},
    {source=[[\input{forbidden}]],foreground="#ffffff"}}
  local helper=vim.fs.joinpath(home,"bin",vim.fn.has("win32")==1 and "lumen-media.exe" or "lumen-media")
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
  return results
end
local a,b=render(),render()
for i=1,3 do assert(a[i].id~=b[i].id and a[i].width==b[i].width and a[i].height==b[i].height) end
vim.fn.delete(dir,"rf")
print("checked packaged Markdown/LaTeX eligibility, vector worker, cache identities and rejected input")
