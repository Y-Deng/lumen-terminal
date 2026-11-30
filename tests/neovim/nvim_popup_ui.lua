-- Real TUI regression: popup pixels must never invalidate document layout.
local report=assert(vim.g.lumen_popup_report)
local buf,win=vim.api.nvim_get_current_buf(),vim.api.nvim_get_current_win()
local namespaces=vim.api.nvim_get_namespaces()
local ns,rows=namespaces["lumen.rich"],namespaces["lumen.rows"]
local lineheight=namespaces['lumen.lineheight.'..win]
local passed,menu,initial,coordinates,source,target={},{},nil,nil,nil,nil
local original_clear,original_redraw=vim.api.nvim_buf_clear_namespace,vim.api.nvim__redraw
local changes,redraws=0,0
local last_frame,frame_count=nil,0
local ready_deadline
local original_send=vim.api.nvim_ui_send
vim.api.nvim_ui_send=function(data)
  local encoded=data:match('777;lumen;(.-)\7')
  if encoded then last_frame=vim.json.decode(vim.base64.decode(encoded));frame_count=frame_count+1 end
  return original_send(data)
end
local function marks()
  return {vim.api.nvim_buf_get_extmarks(buf,ns,0,-1,{details=true}),
    vim.api.nvim_buf_get_extmarks(buf,rows,0,-1,{details=true}),
    lineheight and vim.api.nvim_buf_get_extmarks(buf,lineheight,0,-1,{details=true}) or {}}
end
local function slots()
  local out={}
  for row=1,vim.o.lines do for col=1,vim.o.columns do
    local code=vim.fn.screenchar(row,col)
    if code>=0xf0000 and code<0xff000 then out[#out+1]={row,col,code} end
  end end
  return out
end
local function stable(label)
  assert(vim.deep_equal(initial,marks()),label..": popup rebuilt or moved document extmarks")
  assert(changes==0 and redraws==0,label..": popup forced document redraw/layout")
  -- Neovim can advance changedtick while restoring identical completion text.
  -- Check actual source, not the counter; such a no-op must retain the marks.
  local actual=vim.api.nvim_buf_get_lines(buf,0,-1,false)
  assert(vim.deep_equal(source,actual),label..": source changed: "..vim.inspect(actual))
end
local function finish(err)
  vim.api.nvim_ui_send=original_send
  vim.api.nvim_buf_clear_namespace=original_clear;vim.api.nvim__redraw=original_redraw
  for _,id in pairs(menu) do if vim.api.nvim_win_is_valid(id) then vim.api.nvim_win_close(id,true) end end
  vim.fn.writefile({vim.json.encode({error=err or vim.NIL,passed=passed,layoutClears=changes,forcedRedraws=redraws})},report)
end
local steps={}
local function later(n)
  vim.defer_fn(function()
    -- Rendering is asynchronous. Only the setup stage may wait; all popup
    -- stability assertions retain their original fixed-step behavior.
    if n==2 and ready_deadline and vim.uv.hrtime()<ready_deadline then
      if #marks()[1]~=2 or #slots()<=10 then later(n);return end
    end
    local ok,err=pcall(steps[n])
    if not ok then finish(tostring(err)) elseif n<#steps then later(n+1) else finish() end
  end,450)
end
local function popup(row,col,width,height)
  local b=vim.api.nvim_create_buf(false,true)
  vim.api.nvim_buf_set_lines(b,0,-1,false,{"one","two","three","four"})
  return vim.api.nvim_open_win(b,false,{relative="editor",row=row,col=col,width=width,height=height,border="single",zindex=200})
end
steps[1]=function()
  vim.b.completion=false -- disable Blink only in this disposable fixture
  vim.wo.number=false;vim.wo.relativenumber=false;vim.wo.signcolumn="no";vim.wo.foldcolumn="0"
  source={"POPUP-STABILITY","p","A $a+b+c+d+e+f$ B","","","","Inline $\\frac{abcdefgh}{ijklmno}$ end","TAIL"}
  vim.api.nvim_buf_set_lines(buf,0,-1,false,source)
  vim.bo[buf].filetype="tex";vim.bo[buf].modified=false
  vim.api.nvim_win_set_cursor(win,{1,0})
  ready_deadline=vim.uv.hrtime()+8e9
end
steps[2]=function()
  initial=marks();coordinates=slots()
  assert(#initial[1]==2 and #coordinates>10,"Expected two real math slots; marks="..#initial[1]..", cells="..#coordinates)
  assert(initial[1][1][4].virt_text[1][1]~=" [math] ","First formula must start inline to test popup-induced fallback")
  target=coordinates[1]
  vim.api.nvim_buf_clear_namespace=function(b,n,...)
    if b==buf and (n==ns or n==rows or n==lineheight) then changes=changes+1 end
    return original_clear(b,n,...)
  end
  vim.api.nvim__redraw=function(opts)
    if opts.buf==buf and opts.valid==false then redraws=redraws+1 end
    return original_redraw(opts)
  end
  menu.partial=popup(target[1]-1,target[2]-1,5,2)
end
steps[3]=function()
  stable("Partial floating menu")
  assert(#slots()<#coordinates,"Menu must actually obscure formula cells")
  local cfg=vim.api.nvim_win_get_config(menu.partial);cfg.width=9;cfg.height=3
  vim.api.nvim_win_set_config(menu.partial,cfg)
  vim.api.nvim_buf_set_lines(vim.api.nvim_win_get_buf(menu.partial),0,-1,false,{"updated","candidates","longer","list"})
  vim.api.nvim_exec_autocmds("CompleteChanged",{})
end
steps[4]=function()
  stable("Updated floating menu")
  vim.api.nvim_win_close(menu.partial,true)
end
steps[5]=function()
  stable("Closed floating menu")
  assert(vim.deep_equal(coordinates,slots()),"Formula positions moved after menu closed")
  passed[#passed+1]="Partial floating menu open/update/close preserves extmarks, rows and source"
  -- A full cover used to make the visible-buffer set empty and remove marks.
  menu.full=popup(0,0,vim.o.columns-2,vim.o.lines-3)
end
steps[6]=function()
  stable("Fully covered buffer")
  vim.api.nvim_win_close(menu.full,true)
end
steps[7]=function()
  stable("Uncovered buffer")
  assert(vim.deep_equal(coordinates,slots()),"Uncovering the buffer changed image anchors")
  passed[#passed+1]="Complete occlusion preserves cached document layout"
  vim.o.completeopt="menuone,noselect,noinsert"
  vim.api.nvim_win_set_cursor(win,{2,0})
  vim.cmd("startinsert!")
end
steps[8]=function()
  assert(vim.fn.mode():find("i"),"Fixture did not enter Insert mode")
  vim.fn.complete(1,{"preview","prefix","present","prepare"})
end
steps[9]=function()
  assert(vim.fn.pumvisible()==1,"Real completion popup is missing")
  stable("Built-in completion popup")
  assert(#slots()<#coordinates,"Completion popup must obscure formula cells")
  -- Updating the typed prefix must not clear every formula just because the
  -- buffer changedtick advanced. The fixture deliberately edits no math span.
  vim.api.nvim_buf_set_text(buf,1,1,1,1,{"r"})
  source[2]="pr"
  vim.fn.complete(1,{"prefix","previous","prepare"})
end
steps[10]=function()
  stable("Updated completion popup")
  vim.api.nvim_select_popupmenu_item(1,false,false,{})
end
steps[11]=function()
  stable("Completion selection")
  vim.api.nvim_feedkeys(vim.api.nvim_replace_termcodes("<C-e><Esc>",true,false,true),"n",false)
end
steps[12]=function()
  assert(vim.fn.pumvisible()==0,"Completion popup did not close")
  stable("Dismissed completion popup")
  assert(vim.deep_equal(coordinates,slots()),"Dismissed completion changed image positions")
  passed[#passed+1]="Real completion menu updates/selection/dismissal never reflow formulas"
end
local before_silent
steps[13]=function()
  before_silent=frame_count
  -- Reproduce which-key's eventignore=all + blocking getchar event path.
  local ignore=vim.o.eventignore;vim.o.eventignore='all'
  menu.silent=popup(target[1]-1,target[2]-1,12,4)
  vim.o.eventignore=ignore
  vim.schedule(function()vim.fn.getcharstr()end)
end
local function masked(id)
  local views=dofile(vim.fs.joinpath(vim.env.LUMEN_HOME,'integrations/nvim/windows.lua')).collect()
  local cover
  for _,view in ipairs(views)do if view.win==id then cover=view.outer end end
  assert(cover,'Popup is absent')
  for _,item in ipairs(assert(last_frame).items)do
    assert(item.clips,'Preview has no occlusion clips')
    for _,c in ipairs(item.clips)do
      assert(c.row+c.height<=cover.row or c.row>=cover.row+cover.height or
        c.col+c.width<=cover.col or c.col>=cover.col+cover.width,'Preview paints through popup')
    end
  end
  return cover
end
steps[14]=function()
  assert(frame_count>before_silent,'No geometry frame while getchar waits with no WinNew event')
  masked(menu.silent);stable('Silent getchar popup')
  vim.api.nvim_feedkeys(vim.api.nvim_replace_termcodes('<Esc>',true,false,true),'n',false)
end
steps[15]=function()
  vim.api.nvim_win_close(menu.silent,true)
  passed[#passed+1]='Event-suppressed popup is clipped during getchar without document redraw'
  vim.schedule(function()require('which-key').show({keys='<C-w>'})end)
end
steps[16]=function()
  local found
  for _,w in ipairs(vim.api.nvim_tabpage_list_wins(0))do
    if vim.bo[vim.api.nvim_win_get_buf(w)].filetype=='wk' then found=w end
  end
  assert(found,'Real which-key window did not open')
  local cover=masked(found);stable('Real which-key')
  vim.fn.writefile({vim.json.encode(cover)},(report:gsub('%.json$','-open.json')))
  vim.defer_fn(function()
    vim.api.nvim_feedkeys(vim.api.nvim_replace_termcodes('<Esc>',true,false,true),'n',false)
  end,300)
end
steps[17]=function()
  stable('Dismissed which-key')
  assert(vim.deep_equal(coordinates,slots()),'Which-key dismissal moved anchors')
  passed[#passed+1]='Real which-key window and borders mask previews and preserve layout'
end
later(1)
