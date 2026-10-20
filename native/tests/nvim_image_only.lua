-- Real bundled TeX syntax and real math renderer; only headless transport is captured.
local frames={}
vim.api.nvim_ui_send=function(data)
  local value=data:match('777;lumen;(.-)\7')
  if value then frames[#frames+1]=vim.json.decode(vim.base64.decode(value)) end
end
vim.env.TERM_PROGRAM='LumenIced'
local cache=vim.fn.tempname();vim.fn.mkdir(cache,'p');vim.env.LUMEN_MEDIA_DIR=cache
vim.o.columns=100;vim.o.lines=32;vim.o.laststatus=0
vim.wo.number=false;vim.wo.signcolumn='no';vim.wo.conceallevel=2;vim.wo.concealcursor='nvic'
vim.cmd('syntax enable')
local source={'% image-only regression',
  'BEFORE $e^+e^-\\to\\pi^+\\pi^-+X$ AFTER $\\alpha+\\beta$ END',
  '', 'ANGLE $60^\\circ$ END', '', 'Original Unicode text: π → 中文'}
vim.api.nvim_buf_set_lines(0,0,-1,false,source)
vim.bo.filetype='tex';vim.bo.syntax='tex'
local buf=vim.api.nvim_get_current_buf();local tick=vim.api.nvim_buf_get_changedtick(buf)
local function conceal_count()
  local count=0
  for row,line in ipairs(source) do for col=1,#line do
    if vim.fn.synconcealed(row,col)[1]~=0 then count=count+1 end
  end end
  return count
end
assert(conceal_count()>0,'Fixture must reproduce the bundled Unicode math conceal before the fix')
vim.api.nvim_win_set_cursor(0,{1,0})
local plugin=dofile('native/integrations/nvim/lumen.lua').setup()
local function ready(n)
  plugin.refresh()
  assert(vim.wait(15000,function()return #frames>0 and #frames[#frames].items==n end,20),'Missing native formula assets')
end
ready(3)
assert(conceal_count()==0,'Built-in TeX Unicode conceal competes with native image previews')
assert(vim.b.current_syntax=='tex' and vim.fn.synID(2,10,1)~=0,'TeX syntax highlighting was removed')
vim.api.nvim_win_set_cursor(0,{2,12});ready(2)
assert(conceal_count()==0,'Source editing restored Unicode conceal')
vim.api.nvim_win_set_cursor(0,{1,0});ready(3)
local zen=vim.api.nvim_open_win(buf,true,{relative='editor',row=1,col=8,width=80,height=25,zindex=40})
ready(3);assert(conceal_count()==0,'Zen window restored Unicode conceal')
vim.api.nvim_win_close(zen,true)
-- Re-enabling syntax must not silently reintroduce Unicode substitution.
vim.g.tex_conceal='abdmgsS'
vim.cmd('syntax clear');vim.b.current_syntax=nil;vim.cmd('setlocal syntax=tex')
assert(vim.wait(2000,function()return conceal_count()==0 end,20),'Syntax reload restored Unicode conceal')
ready(3)
vim.bo.filetype='plaintex';vim.bo.syntax='plaintex'
assert(vim.wait(2000,function()return conceal_count()==0 end,20),'Plain TeX restored Unicode conceal')
ready(3)
assert(vim.api.nvim_buf_get_changedtick(buf)==tick and vim.deep_equal(source,vim.api.nvim_buf_get_lines(buf,0,-1,false)))
plugin.disable();assert(conceal_count()==0,'Disabling images should show raw source, not Unicode math')
vim.api.nvim_exec_autocmds('VimLeavePre',{});vim.wait(100)
assert(#vim.fn.glob(cache..'/*.lmp',false,true)==0)
vim.fn.delete(cache,'d')
print('PASS: image-only TeX preview in normal/Zen windows, raw source while editing, syntax reload and highlighting; source unchanged')
