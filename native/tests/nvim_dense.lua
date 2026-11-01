-- Real Neovim + shipped helper. All edits are in a scratch buffer, never a user file.
local frames={}
vim.api.nvim_ui_send=function(data)
  local encoded=data:match("777;lumen;(.-)\7")
  if encoded then frames[#frames+1]=vim.json.decode(vim.base64.decode(encoded)) end
end
local dir=vim.fn.tempname(); vim.fn.mkdir(dir,"p")
vim.env.LUMEN_MEDIA_DIR=dir; vim.env.TERM_PROGRAM="LumenIced"
-- Headless redraw uses an 80x24 fallback grid; stay inside that real viewport.
vim.o.columns=80; vim.o.lines=24; vim.o.laststatus=0; vim.wo.number=false; vim.wo.signcolumn="no"; vim.wo.wrap=false
local lines={"Dense test", "$\\notARealCommand{x}$"}
for row=1,20 do
  local line={}
  for col=1,13 do
    local n=(row-1)*13+col
    if n<=256 then line[#line+1]="$x_{"..n.."}$" end
  end
  lines[#lines+1]=table.concat(line," ")
end
vim.api.nvim_buf_set_lines(0,0,-1,false,lines); vim.api.nvim_win_set_cursor(0,{1,0})
local tick=vim.api.nvim_buf_get_changedtick(0)
local plugin=dofile("native/integrations/nvim/lumen.lua").setup()
local function last() return frames[#frames] or {items={}} end
local ready=vim.wait(25000,function() return #last().items==256 end,20)
assert(ready,"Dense formulas stalled: "..#last().items.." "..vim.inspect(vim.fn.getwininfo()).." "..vim.inspect(vim.diagnostic.get(0)))
local rich=vim.api.nvim_get_namespaces()["lumen.rich"]
local errors=vim.api.nvim_get_namespaces()["lumen.errors"]
local diagnostics=vim.diagnostic.get(0,{namespace=errors})
assert(#diagnostics==1 and diagnostics[1].lnum==1, vim.inspect(diagnostics))
assert(diagnostics[1].message:find("notARealCommand"),diagnostics[1].message)
local anchors={}
for _,i in ipairs(last().items) do assert(i.anchor>=0xf0000); assert(not anchors[i.anchor]); anchors[i.anchor]=true end
assert(#vim.api.nvim_buf_get_extmarks(0,rich,0,-1,{})==256)
local count=#frames
for _=1,5 do plugin.refresh(); vim.wait(40) end
assert(#frames==count,"Completed dense frame keeps retransmitting")
assert(vim.api.nvim_buf_get_changedtick(0)==tick and vim.deep_equal(lines,vim.api.nvim_buf_get_lines(0,0,-1,false)),"Renderer changed source")
vim.cmd.LumenErrors()
local list=vim.fn.getloclist(0)
assert(#list==1 and list[1].lnum==2,"Error details have no correct location")
vim.cmd.lclose()
vim.api.nvim_buf_set_lines(0,1,2,false,{"Error corrected in scratch buffer"}); plugin.refresh()
assert(vim.wait(2000,function() return #vim.diagnostic.get(0,{namespace=errors})==0 end,20),"Stale diagnostic after edit")
local endline=vim.api.nvim_buf_line_count(0)-1
local tail=vim.api.nvim_buf_get_lines(0,endline,endline+1,false)[1]
vim.api.nvim_buf_set_lines(0,endline,endline+1,false,{tail.." $x_{257}$"}); plugin.refresh()
assert(vim.wait(2000,function()
  local ds=vim.diagnostic.get(0,{namespace=errors})
  return #ds==1 and ds[1].message:find("limit %(256%)")
end,20),"Resource limit was silent")
-- More placements than the slot pool across successive frames. Repeated
-- content shares pixels, never layout identity; recycled slots remain unique.
for cycle=1,3 do
  local repeated={'Repeated formulas'}
  for row=1,20 do
    local parts={string.rep(' ',cycle)}
    for col=1,13 do if (row-1)*13+col<=256 then parts[#parts+1]='$D_g$' end end
    repeated[#repeated+1]=table.concat(parts,' ')
  end
  vim.api.nvim_buf_set_lines(0,0,-1,false,repeated);plugin.refresh();vim.wait(100)
  assert(vim.wait(10000,function()return #last().items==256 and #last().images==1 end,20),
    'Repeated formulas lost shared pixels or distinct placements')
  local unique={}
  for _,item in ipairs(last().items) do assert(not unique[item.anchor]);unique[item.anchor]=true end
  assert(vim.deep_equal(repeated,vim.api.nvim_buf_get_lines(0,0,-1,false)))
end
print('PASS: 768 repeated formula placements recycle unique slots while sharing one raster')
-- Changing the viewport releases old slots and resumes requests instead of starving.
vim.api.nvim_buf_set_lines(0,0,-1,false,{"Numbered", "$$", "\\frac{a+b}{c} \\tag{A.1}", "$$", "tail"})
vim.api.nvim_win_set_cursor(0,{1,0}); plugin.refresh()
assert(vim.wait(10000,function() return #last().items==1 and not last().items[1].anchor end,20),"Numbered display formula failed")
assert(#vim.diagnostic.get(0,{namespace=errors})==0)
plugin.disable(); assert(#vim.diagnostic.get(0,{namespace=errors})==0)
vim.api.nvim_exec_autocmds("VimLeavePre",{}); vim.wait(100)
assert(#vim.fn.glob(dir.."/*.lmp",false,true)==0,"Dense cache leak")
vim.fn.delete(dir,"d")
print("PASS: 256 formulas, numbered display, isolated failures, diagnostic locations and cleanup; source unchanged")
