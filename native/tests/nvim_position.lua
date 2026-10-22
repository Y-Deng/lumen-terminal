-- Real Neovim geometry/helper with captured headless transport. SafeState is
-- explicitly dispatched here; the TUI companion checks actual idle events.
local frames={}
vim.api.nvim_ui_send=function(data)
  local encoded=data:match('777;lumen;(.-)\7')
  if encoded then frames[#frames+1]=vim.json.decode(vim.base64.decode(encoded)) end
end
local dir=vim.fn.tempname();vim.fn.mkdir(dir,'p')
vim.env.LUMEN_MEDIA_DIR=dir;vim.env.TERM_PROGRAM='LumenIced'
vim.o.columns=80;vim.o.lines=40;vim.o.laststatus=0
vim.wo.number=false;vim.wo.signcolumn='no';vim.wo.foldcolumn='0';vim.wo.wrap=true
local source={'HEADING',string.rep('wrapping prose ',24),'$$x^2+y^2$$','tail'}
local buf=vim.api.nvim_get_current_buf();local win=vim.api.nvim_get_current_win()
vim.api.nvim_buf_set_lines(buf,0,-1,false,source);vim.api.nvim_win_set_cursor(win,{1,0})
local plugin=dofile('native/integrations/nvim/lumen.lua').setup({math_rows=3})
local function item()
  for _,i in ipairs(frames[#frames] and frames[#frames].items or {}) do
    if i.id==win..':'..buf..':3' then return i end
  end
end
assert(vim.wait(15000,function()return item()~=nil end,20),'Initial display formula missing')
local function check(label)
  vim.cmd('redraw')
  vim.api.nvim_exec_autocmds('SafeState',{})
  assert(vim.wait(1000,function()
    return item() and item().row==vim.fn.screenpos(win,3,1).row-1
      and item().col==vim.fn.getwininfo(win)[1].textoff
  end,20),label..': stale preview row '..vim.inspect(item())..' expected '..vim.inspect(vim.fn.screenpos(win,3,1)))
end
check('initial')
local row=item().row
vim.wo.wrap=false
check('wrap off without cursor movement')
assert(item().row<row,'Fixture must change geometry')
vim.wo.wrap=true;check('wrap on')
vim.wo.foldmethod='manual';vim.cmd('2,2fold');check('closed fold')
vim.cmd('2foldopen');check('opened fold')
vim.wo.number=true;vim.wo.numberwidth=6;check('number column')
assert(item().col==vim.fn.getwininfo(win)[1].textoff,'Stale preview column')
local count=#frames
for _=1,5 do vim.api.nvim_exec_autocmds('SafeState',{});vim.wait(40) end
assert(#frames==count,'Idle geometry observer resends identical frames')
assert(vim.deep_equal(source,vim.api.nvim_buf_get_lines(buf,0,-1,false)),'Source modified')
plugin.disable();vim.api.nvim_exec_autocmds('VimLeavePre',{});vim.wait(100)
vim.fn.delete(dir,'d')
print('PASS: idle geometry refresh tracks wrap, folds and number columns without cursor movement or repeated frames')
