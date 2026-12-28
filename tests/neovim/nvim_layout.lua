-- Real Neovim extmarks and real helper; only the absent headless UI transport is captured.
local original_send = vim.api.nvim_ui_send
local frames = {}
vim.api.nvim_ui_send = function(data)
  local encoded = data:match("777;lumen;(.-)\7")
  if encoded then frames[#frames+1] = vim.json.decode(vim.base64.decode(encoded)) end
end
local dir = vim.fn.tempname(); vim.fn.mkdir(dir, "p")
vim.env.LUMEN_MEDIA_DIR = dir; vim.env.TERM_PROGRAM = "LumenIced"
vim.o.columns=80; vim.o.lines=30; vim.o.laststatus=0
vim.bo.filetype='tex'
vim.wo.number=false; vim.wo.signcolumn="no"; vim.wo.conceallevel=0; vim.wo.concealcursor="i"; vim.wo.linebreak=true
local lines={"heading", "", "fragment into a $\\pi^+\\pi^-$ pair.", "中文 $\\alpha$ 和 $\\beta$ end", "last line"}
vim.api.nvim_buf_set_lines(0,0,-1,false,lines); vim.api.nvim_win_set_cursor(0,{1,0})
local tick=vim.api.nvim_buf_get_changedtick(0)
local plugin=dofile("integrations/nvim/lumen.lua").setup()
assert(vim.wait(15000,function() return #frames>0 and #frames[#frames].items==3 end,20), "No rendered slots: "..vim.inspect(frames))
local ns=vim.api.nvim_get_namespaces()["lumen.rich"]
local marks=vim.api.nvim_buf_get_extmarks(0,ns,0,-1,{details=true})
assert(#marks==3 and marks[1][4].conceal=="")
assert(vim.wo.linebreak, "Preview changed the user's word-wrap preference")
assert(marks[1][4].virt_text_pos=="inline" and marks[1][3]==16 and marks[1][4].end_col==#"fragment into a $\\pi^+\\pi^-$")
local width=vim.fn.strdisplaywidth(marks[1][4].virt_text[1][1])
assert(width>0 and width<13, "Source width was not compacted")
local last=#frames
for _=1,10 do
  vim.api.nvim_win_set_cursor(0,{3,4}); plugin.refresh(); vim.wait(40)
  vim.api.nvim_win_set_cursor(0,{1,2}); plugin.refresh(); vim.wait(40)
end
assert(#frames==last, "Cursor movement resent identical frames")
assert(vim.deep_equal(marks,vim.api.nvim_buf_get_extmarks(0,ns,0,-1,{details=true})),
  "Cursor in plain or mixed prose rebuilt inline marks")
assert(vim.api.nvim_buf_get_changedtick(0)==tick and vim.deep_equal(lines,vim.api.nvim_buf_get_lines(0,0,-1,false)))
local before=vim.api.nvim_buf_get_extmarks(0,ns,0,-1,{details=true})
vim.api.nvim_buf_set_text(0,0,#lines[1],0,#lines[1],{"!"});lines[1]=lines[1].."!"
plugin.refresh();vim.wait(150)
assert(vim.deep_equal(before,vim.api.nvim_buf_get_extmarks(0,ns,0,-1,{details=true})),
  "Typing outside math rebuilt unrelated formula marks")
-- Replacement APIs can invalidate/move extmarks even for identical source.
vim.api.nvim_buf_set_lines(0,0,-1,false,lines);plugin.refresh();vim.wait(150)
local replaced=vim.api.nvim_buf_get_extmarks(0,ns,0,-1,{details=true})
assert(#replaced==#before)
for n,m in ipairs(replaced) do
  assert(m[2]==before[n][2] and m[3]==before[n][3] and m[4].end_col==before[n][4].end_col,
    "Identical buffer replacement reused stale mark ranges")
end
print("PASS: text-only edits retain marks; identical buffer replacement repairs invalid ranges")
vim.api.nvim_win_set_cursor(0,{3,18}); plugin.refresh()
assert(vim.wait(2000,function() return #frames[#frames].items==2 end,20), "Cursor in source did not reveal it")
plugin.disable()
assert(#vim.api.nvim_buf_get_extmarks(0,ns,0,-1,{details=true})==0)
assert(vim.wo.conceallevel==0 and vim.wo.concealcursor=="i", "Conceal options not restored")
assert(vim.wo.linebreak, "Word-wrap preference not restored")
vim.api.nvim_exec_autocmds("VimLeavePre",{})
plugin.refresh(); vim.wait(100)
assert(#vim.fn.glob(dir.."/*.lmp",false,true)==0,"Math cache not cleaned")
-- Exit/reset can precede a completed helper's scheduled callback. Its owned
-- files must still be reclaimed; another owner's cache must never be removed.
local broker=dofile("integrations/nvim/math.lua")
local batch={}
for n=1,24 do batch[n]={source="x^"..n,foreground="#ffffff",compact=true} end
broker.prepare(batch,function() end)
vim.uv.sleep(500)
broker.reset()
vim.wait(100)
assert(#vim.fn.glob(dir.."/*.lmp",false,true)==0,"Cancelled batch leaked private rasters")
vim.fn.delete(dir,"d"); vim.api.nvim_ui_send=original_send
print("PASS: prerendered compact slots, no cursor refresh, source unchanged, options and cache restored")
