-- Actual TUI idle events, real math/image helpers; no manual LumenRefresh.
local report=assert(vim.g.lumen_position_report)
local frames,passed={},{}
local send=vim.api.nvim_ui_send
vim.api.nvim_ui_send=function(data)
  local encoded=data:match('777;lumen;(.-)\7')
  if encoded then frames[#frames+1]=vim.json.decode(vim.base64.decode(encoded)) end
  return send(data)
end
local buf=vim.api.nvim_get_current_buf()
local source={'IDLE-GEOMETRY',string.rep('wrapping prose ',24),'$$x^2+y^2$$','',
  '![preview](中文 image.png)','TAIL'}
local expected,first_row,menu,idle_frames
local function check(label)
  local last=assert(frames[#frames],label..': no frame')
  local count=0;expected={}
  for _,item in ipairs(last.items) do
    if not item.anchor then
      local win,b,row=item.id:match('^(%d+):(%d+):(%d+)$')
      win,b,row=tonumber(win),tonumber(b),tonumber(row)
      if b==buf and vim.api.nvim_win_is_valid(win) then
        local pos=vim.fn.screenpos(win,row,1)
        assert(pos.row>0 and item.row==pos.row-1,label..': stale row '..vim.inspect(item)..' vs '..vim.inspect(pos))
        assert(item.col==vim.fn.getwininfo(win)[1].wincol-1+vim.fn.getwininfo(win)[1].textoff
          or item.col==pos.col-1,label..': stale text column')
        count=count+1;expected[#expected+1]={id=item.id,row=item.row,col=item.col,width=item.width,height=item.height}
      end
    end
  end
  assert(count>=2,label..': expected display math and image')
  assert(vim.deep_equal(source,vim.api.nvim_buf_get_lines(buf,0,-1,false)),'Source was modified')
  return last.items[1].row
end
local function eachwin(f)
  for _,win in ipairs(vim.api.nvim_tabpage_list_wins(0)) do
    if vim.api.nvim_win_get_buf(win)==buf then vim.api.nvim_win_call(win,f) end
  end
end
local steps={}
steps[1]=function()
  vim.api.nvim_buf_set_name(buf,vim.fs.joinpath(vim.fs.dirname(report),'position-'..vim.fn.fnamemodify(report,':t')..'.md'))
  vim.api.nvim_buf_set_lines(buf,0,-1,false,source);vim.bo[buf].filetype='markdown';vim.bo[buf].modified=false
  eachwin(function()
    vim.wo.wrap=true;vim.wo.linebreak=false;vim.wo.number=false;vim.wo.relativenumber=false
    vim.wo.signcolumn='no';vim.wo.foldcolumn='0';vim.wo.foldmethod='manual';vim.api.nvim_win_set_cursor(0,{1,0})
  end)
end
steps[2]=function()first_row=check('initial');eachwin(function()vim.wo.wrap=false end)end
steps[3]=function()
  assert(check('nowrap')<first_row,'Fixture did not reflow')
  passed[#passed+1]='Math and image follow wrap changes without cursor movement'
  eachwin(function()vim.wo.wrap=true end)
end
steps[4]=function()check('wrap restored');eachwin(function()vim.cmd('2,2fold')end)end
steps[5]=function()
  assert(check('fold closed')<first_row,'Fold did not change screen height')
  eachwin(function()vim.cmd('2foldopen')end)
end
steps[6]=function()
  check('fold opened');passed[#passed+1]='Closed/opened folds update absolute preview rows'
  eachwin(function()vim.wo.number=true;vim.wo.numberwidth=6 end)
end
steps[7]=function()
  check('number column');passed[#passed+1]='Number-column changes update preview width and column'
  local b=vim.api.nvim_create_buf(false,true);vim.api.nvim_buf_set_lines(b,0,-1,false,{'MENU'})
  menu=vim.api.nvim_open_win(b,false,{relative='editor',row=2,col=20,width=8,height=2,zindex=200})
end
steps[8]=function()
  check('menu opened')
  local cfg=vim.api.nvim_win_get_config(menu);cfg.col=40;cfg.row=8;vim.api.nvim_win_set_config(menu,cfg)
end
steps[9]=function()
  check('menu moved');vim.api.nvim_win_close(menu,true)
end
steps[10]=function()check('menu closed');idle_frames=#frames end
steps[11]=function()
  check('idle');assert(#frames==idle_frames,'Idle observer resends unchanged frames')
  passed[#passed+1]='Floating menu moves/cleanup and idle observation preserve source without repeated frames'
end
local function finish(err)
  vim.api.nvim_ui_send=send
  if menu and vim.api.nvim_win_is_valid(menu)then vim.api.nvim_win_close(menu,true)end
  vim.fn.writefile({vim.json.encode({error=err or vim.NIL,passed=passed,expected=expected,frames=#frames})},report)
end
local function later(n)
  vim.defer_fn(function()
    local ok,err=pcall(steps[n])
    if not ok then finish(tostring(err))elseif n<#steps then later(n+1)else finish()end
  end,n==2 and 1600 or 500)
end
later(1)
