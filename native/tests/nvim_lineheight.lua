-- Real Neovim extmarks: sparse source line numbers must not break layout caches.
local reserve=dofile('native/integrations/nvim/lineheight.lua')
local win,buf=vim.api.nvim_get_current_win(),vim.api.nvim_get_current_buf()
vim.o.columns=80;vim.o.lines=40;vim.wo.number=false;vim.wo.signcolumn='no'
local lines={};for n=1,20000 do lines[n]='ordinary prose' end
local positions={1,38,501,10001,19999}
for _,line in ipairs(positions) do lines[line]='test $\\frac{1}{2}$' end
vim.api.nvim_buf_set_lines(buf,0,-1,false,lines)
local function block(line)
  return {first=line,start_col=6,end_col=#lines[line],anchor=0xf0000,columns=5,above=1,extra=1,key=tostring(line)}
end
local clear=vim.api.nvim_buf_clear_namespace
local cleared=0
vim.api.nvim_buf_clear_namespace=function(...)cleared=cleared+1;return clear(...)end
for _,line in ipairs(positions) do
  local blocks={block(line)}
  reserve.apply(win,buf,blocks,80)
  local before=cleared
  reserve.apply(win,buf,blocks,80)
  assert(cleared==before,'Unchanged high-line layout was rebuilt: '..line)
end
local blocks={block(38),block(501),block(10001),block(19999)}
reserve.apply(win,buf,blocks,80)
local before=cleared
vim.api.nvim_buf_set_text(buf,99,0,99,0,{'unrelated '})
reserve.apply(win,buf,blocks,80)
assert(cleared==before,'Unrelated text invalidated sparse layout')
vim.api.nvim_buf_set_text(buf,37,0,37,1,{'T'})
reserve.apply(win,buf,blocks,80)
assert(cleared==before+1,'Changed formula paragraph reused a stale signature')
reserve.apply(win,buf,{},80)
reserve.reset()
vim.api.nvim_buf_clear_namespace=clear
print('PASS: sparse source rows 1/38/501/10001/19999, distant groups, stable cache and targeted invalidation')

-- Exercise the real refresh/recovery path under an injected layout API fault.
vim.api.nvim_buf_set_lines(buf,0,-1,false,{'plain text'})
vim.env.TERM_PROGRAM='LumenIced'
local notify,send,scope=vim.notify,vim.api.nvim_ui_send,vim.api.nvim__ns_set
local warnings,fail,successes=0,true,0
vim.notify=function(message)
  assert(message:find('injected line%-height failure'),'Unexpected warning: '..message)
  warnings=warnings+1
end
vim.api.nvim_ui_send=function()end -- no TUI transport in this headless test
vim.api.nvim__ns_set=function(...)
  if fail then error('injected line-height failure',0) end
  successes=successes+1;return scope(...)
end
local plugin=dofile('native/integrations/nvim/lumen.lua').setup()
assert(vim.wait(2000,function()return warnings==1 end,20),'Initial layout fault was not reported')
for _=1,8 do plugin.refresh();vim.wait(60) end
assert(warnings==1,'Repeated layout failure floods notifications')
fail=false;plugin.refresh()
assert(vim.wait(2000,function()return successes>0 end,20),'Preview did not recover after the fault cleared')
fail=true;vim.cmd('LumenInlineRows 1')
assert(vim.wait(2000,function()return warnings==2 end,20),'A new failure after recovery was suppressed')
plugin.disable();vim.api.nvim_exec_autocmds('VimLeavePre',{})
vim.notify=notify;vim.api.nvim_ui_send=send;vim.api.nvim__ns_set=scope
print('PASS: repeated layout errors notify once, recovery succeeds and a later fault is reported again')
