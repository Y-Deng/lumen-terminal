-- Invoked through the packaged launcher by apps/lumen-rune/test-focus.mjs.
-- No redraw!, manual event dispatch or forced refresh between cursor moves.
local api=vim.api
local name=assert(vim.env.LUMEN_FOCUS_CASE)
local frame,records=nil,{}
api.nvim_ui_send=function(data)
  local b=data:match("777;lumen;(.-)\7")
  if b then frame=vim.json.decode(vim.base64.decode(b)) end
end
vim.o.columns=165
vim.o.lines=60

local function screen(row)
  local r=vim.fn.screenpos(0,row,1).row
  assert(r>0,"offscreen row "..row)
  local text={}
  for c=1,vim.o.columns do
    local ch=vim.fn.screenstring(r,c)
    if vim.fn.char2nr(ch)>=0xf0000 then ch="@" end
    text[#text+1]=ch
  end
  return vim.trim(table.concat(text))
end
local function count(row)
  local n=0
  for _,item in ipairs(frame and frame.items or {}) do
    local ob=item.object
    if ob then
      assert(ob.kind~="paragraph","unexpected prose replacement")
      if tonumber(ob.origin:match(":(%d+)$"))==row then n=n+1 end
    end
  end
  return n
end
local function check(row,want,avoid,expected)
  local actual=screen(row)
  for _,s in ipairs(want or {}) do assert(actual:find(s,1,true),"missing "..s.." in "..actual) end
  for _,s in ipairs(avoid or {}) do assert(not actual:find(s,1,true),"unexpected "..s.." in "..actual) end
  local n=count(row)
  if expected then assert(n==expected,"row "..row..": previews "..n..", expected "..expected..", "..actual) end
  records[#records+1]={row=row,text=actual,previews=n,mode=api.nvim_get_mode().mode}
end
local function wait(ms) coroutine.yield(ms or 115) end
local function move(row,needle,offset)
  local s=api.nvim_buf_get_lines(0,row-1,row,false)[1]
  local pos=needle and assert(s:find(needle,1,true),needle) or 1
  api.nvim_win_set_cursor(0,{row,pos-1+(offset or 0)})
  wait()
end
local function type_keys(keys)
  api.nvim_input(keys)
  wait(165)
end
local function marks(row)
  return api.nvim_buf_get_extmarks(0,api.nvim_get_namespaces()["lumen.rich"],{row-1,0},{row-1,-1},{details=true})
end
local function ink(row,word,rgb)
  local s=api.nvim_buf_get_lines(0,row-1,row,false)[1]
  for _,m in ipairs(marks(row)) do
    local hl=m[4].hl_group
    if hl and s:sub(m[3]+1,m[4].end_col)==word then
      assert(api.nvim_get_hl(0,{name=hl,link=false}).fg==rgb,hl)
      return
    end
  end
  error("missing color mark for "..word)
end
local function basic()
  local tokens={"**BOLD**","*ITALIC*","~~STRIKE~~","`CODE`","[LINK](url.md)"}
  local labels={"BOLD","ITALIC","STRIKE","CODE","LINK"}
  local function only(i)
    local hidden=vim.deepcopy(tokens)
    table.remove(hidden,i)
    check(2,{tokens[i]},hidden)
  end
  check(2,labels,tokens)
  for i,token in ipairs(tokens) do
    move(2,token);only(i)
    move(2,labels[i],1);only(i)
    if i==1 then
      type_keys("i");assert(api.nvim_get_mode().mode=="i");only(i)
      type_keys("<Esc>");only(i)
    end
    move(2,token,#token-1);only(i)
    move(2,token,#token);check(2,labels,tokens)
  end
  move(2,"url.md",2);only(5)
  move(1);check(2,labels,tokens)
  vim.cmd.LumenToggle();wait(250)
  move(2,"BOLD");check(2,tokens)
  vim.cmd.LumenToggle();wait(680);only(1)
  move(1);check(2,labels,tokens)
end

local function markdown()
  ink(5,"RED",0xff0000);ink(5,"BLUE",0x68cbff);ink(6,"AMBER",0xff8000)
  check(8,{"SAME","AFTER"},{"**","*AFTER*","$"},2)
  local stable=marks(8)
  move(3,"**中文",2);check(3,{"**中文**"},{"__","_EM_","***","&amp;"})
  move(3,"STRONG");check(3,{"__STRONG__"},{"**","_EM_"})
  move(3,"_EM_",1);check(3,{"_EM_"},{"__","**"})
  move(3,"BOTH");check(3,{"***BOTH***"},{"__","_EM_"})
  move(3,"amp");check(3,{"&amp;"},{"*","_"})
  move(4,"inner");check(4,{"*inner*"},{"**","path.md"})
  move(4,"OUTER");check(4,{"**OUTER inner end**"},{"path.md"})
  move(4,"nested");check(4,{"**nested**"},{"path.md","**OUTER"})
  move(4,"label");check(4,{"[nested label](path.md)"},{"**"})
  move(5,"RED");check(5,{'<font color="red">RED</font>'},{"<span"})
  move(5,"BLUE");check(5,{"<span",'#68cbff'},{"<font"})
  move(6,"AMBER");check(6,{[[\textcolor[RGB]{255,128,0}{AMBER}]]},{[[\textbf]],[[\textit]]})
  move(6,"TEX");check(6,{[[\textbf{TEX}]]},{[[\textcolor]],[[\textit]]})
  move(7,"literal");check(7,{"`**literal** $x$ <font","</font>`"},nil,0)
  move(8,"SAME");check(8,{"**SAME**"},{"$","*AFTER*"},2)
  assert(vim.deep_equal(stable,marks(8)),"unrelated math anchors changed")
  move(8,"x+1");check(8,{"$x+1$"},{"$y+2$","*"},1)
  move(8,"AFTER");check(8,{"*AFTER*"},{"$","**"},2)
  move(8,"text");check(8,{"SAME","AFTER"},{"$","*"},2)
  move(9);check(9,{"# **TITLE** $z$"},nil,0)
  move(13,"CELL");check(13,{"**CELL**"});check(11,nil,nil,0);check(9,nil,nil,1)
  move(16);check(15,{"$$"},nil,0);check(11,nil,nil,1)
  move(19,"plot");check(19,{"![plot](sample.png)"},nil,0);check(15,nil,nil,1)
  move(22);check(22,{"**LITERAL** $b$"},nil,0);check(19,nil,nil,1)
  check(21,{"```markdown"});check(23,{"```"})
  move(25);check(25,{"Ordinary text after all previews."},nil,0)
  check(22,{"**LITERAL** $b$"},nil,0)
  assert(vim.fn.screenpos(0,23,1).row==vim.fn.screenpos(0,24,1).row,
    "fence delimiter stayed visible after leaving")
  move(27,"BLUE");check(27,{[[\textcolor[HTML]{11aaff}{BLUE inner]]},{"$","*"},1)
  move(27,"inner");check(27,{"**inner**"},{"textcolor","$"},1)
  move(27,"$z$");check(27,{"$z$"},{"textcolor","*"},0)
  move(27,"end");check(27,{"*end*"},{"textcolor","$","**"},1)
end

-- Check the actual screen and OSC frame, including the second occurrence
-- of an identical formula. Positions in nvim_win_set_cursor are byte offsets.
local function mixed_line()
  local ref=[[\eqref{eq:n}]]
  local function all()
    check(25,{"中文 test","see","(7)","end."},{"$",ref},2)
  end
  move(25,"test");all()
  move(25,"u+1");check(25,{"$u+1$","(7)"},{"$v+2$",ref},1)
  move(25,"see");all()
  move(25,"eq:n");check(25,{ref},{"$","(7)"},2)
  move(25,"and");all()
  move(25,"v+2");check(25,{"(7)","$v+2$"},{"$u+1$",ref},1)
  move(25,"end");all()
  move(26,"d^2");check(26,{"repeat $d^2$ then"},{"then $d^2$"},1)
  move(26,"then");check(26,{"then"},{"$"},2)
  move(26,"then",#"then $");check(26,{"then $d^2$ end"},{"repeat $d^2$"},1)
  move(26,"end");check(26,{"then"},{"$"},2)
end
local function tex()
  check(2,{"This BOLD then ITALIC then EMPH."},{"\\"})
  ink(3,"RED",0xff0000);ink(3,"BLUE",0x0000ff)
  ink(4,"AMBER",0xffaa11);ink(4,"SKY",0x0080ff);ink(4,"LEAF",0x80ff00)
  move(2,"BOLD");check(2,{[[\textbf{BOLD}]]},{[[\textit]],[[\emph]]})
  move(2,"ITALIC");check(2,{[[\textit{ITALIC}]]},{[[\textbf]],[[\emph]]})
  move(2,"EMPH");check(2,{[[\emph{EMPH}]]},{[[\textbf]],[[\textit]]})
  move(3,"RED");check(3,{[[\textcolor{red}{RED}]]},{[[\color]]})
  type_keys("i");check(3,{[[\textcolor{red}{RED}]]},{[[\color]]})
  type_keys("<Esc>")
  move(3,"BLUE");check(3,{[[{\color{blue}BLUE}]]},{[[\textcolor]]})
  move(4,"SKY");check(4,{[[\textcolor[RGB]{0,128,255}{SKY}]]},{"[HTML]","[rgb]"})
  move(5,"eq:n");check(5,{[[~\eqref{eq:n}]]},{"$","\\textit"},1)
  move(5,"WORD");check(5,{"(7)",[[\textit{WORD}]]},{"$","\\eqref"},1)
  move(5,"p^2");check(5,{"(7)","$p^2$"},{"\\textit"},0)
  move(6);check(6,{[[\section{TITLE $u$}]]},nil,0)
  move(9);check(7,{[[\begin{tabular}]]},nil,0);check(6,nil,nil,1)
  move(12);check(11,{[[\begin{equation}]]},nil,0);check(7,nil,nil,1)
  move(15);check(15,{[[\includegraphics{sample.png}]]},nil,0);check(11,nil,nil,1)
  move(16);check(15,nil,nil,1)
  move(18,"INNER");check(18,{[[\textit{INNER}]]},{[[\textbf]]})
  move(18,"OUTER");check(18,{[[\textbf{OUTER INNER end}]]},{[[\textit]]})
  move(1)
  check(19,{[[\textbf{CODE} $i$]],[[\textbf{COMMENT}]]},{[[\textit]]},0)
  check(21,{[[\textcolor{red}{RAW} and $z$]]},nil,0)
  check(23,{[[\textcolor{not-a-name}{raw}]],[[\textbf{open.]]},nil,0)
  move(24,"AMBER");check(24,{[[\textcolor{orange}{AMBER]]},{"$","\\color"},3)
  move(24,"$b$");check(24,{"$b$"},{"$a$","$c$","color"},2)
  move(24,"and");check(24,{"AMBER","BLUE"},{"$","color"},3)
  mixed_line()
  local original=api.nvim_get_current_win()
  local zen=assert(Snacks.zen())
  wait(380)
  assert(zen.win~=original and zen.win==api.nvim_get_current_win()
    and api.nvim_win_get_config(zen.win).relative~=""
    and api.nvim_win_get_buf(original)==api.nvim_win_get_buf(zen.win),
    vim.inspect({parent=original,zen=zen.win,current=api.nvim_get_current_win()}))
  mixed_line()
  zen:close()
  wait(380)
  assert(original==api.nvim_get_current_win())
  move(1)
end

local function edit()
  local md=name~="mixed.tex"
  local function bold(value) return md and "**"..value.."**" or "\\textbf{"..value.."}" end
  local s=api.nvim_buf_get_lines(0,1,2,false)[1]
  move(2,"BOLD")
  type_keys("iZ")
  -- The real completion menu may cover the cursor and insert ghost text.
  -- Test the buffer while it is open, then read the unobstructed cell grid.
  assert(api.nvim_get_current_line()==s:gsub("BOLD","ZBOLD",1))
  type_keys("<Esc>")
  check(2,{bold("ZBOLD"),"ITALIC"},{"*ITALIC*","\\textit"})
  move(2,"ITALIC")
  check(2,{"ZBOLD",md and "*ITALIC*" or "\\textit{ITALIC}"},{bold("ZBOLD")})
  vim.cmd("silent undo");wait(260)
  assert(api.nvim_buf_get_lines(0,1,2,false)[1]==s and not vim.bo.modified)
  move(1)
  check(2,{"BOLD","ITALIC"},{"*","\\textbf","\\textit"})
end

local function run()
  wait(1500)
  local tick=api.nvim_buf_get_changedtick(0)
  check(1,{name=="plain.md" and "Ordinary text" or "Plain text"},nil,0)
  if name=="mixed.tex" then tex() else basic();if name=="mixed.md" then markdown() end end
  assert(api.nvim_buf_get_changedtick(0)==tick and not vim.bo.modified)
  edit()
  assert(#vim.diagnostic.get(0,{namespace=api.nvim_get_namespaces()["lumen.errors"]})==0)
  vim.fn.writefile({vim.json.encode(records)},name..".json")
end

local co=coroutine.create(run)
local function resume()
  local ok,delay=coroutine.resume(co)
  if not ok then
    vim.fn.writefile(vim.split(debug.traceback(co,delay),"\n"),"failure.txt")
    vim.cmd("cquit 2")
  elseif coroutine.status(co)=="dead" then vim.cmd("qa!")
  else vim.defer_fn(resume,delay) end
end
api.nvim_create_autocmd("VimEnter",{once=true,callback=resume})
vim.defer_fn(function() vim.cmd("cquit 3") end,36000)
