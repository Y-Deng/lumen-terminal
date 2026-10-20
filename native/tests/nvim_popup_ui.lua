-- Real TUI regression: popup pixels must never invalidate document layout.
local report=assert(vim.g.lumen_popup_report)
local buf,win=vim.api.nvim_get_current_buf(),vim.api.nvim_get_current_win()
local namespaces=vim.api.nvim_get_namespaces()
local ns,rows=namespaces["lumen.rich"],namespaces["lumen.rows"]
local passed,menu,initial,coordinates,source,target={},{},nil,nil,nil,nil
local original_clear,original_redraw=vim.api.nvim_buf_clear_namespace,vim.api.nvim__redraw
local changes,redraws=0,0
local function marks()
  return {vim.api.nvim_buf_get_extmarks(buf,ns,0,-1,{details=true}),
    vim.api.nvim_buf_get_extmarks(buf,rows,0,-1,{details=true})}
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
  vim.api.nvim_buf_clear_namespace=original_clear;vim.api.nvim__redraw=original_redraw
  for _,id in pairs(menu) do if vim.api.nvim_win_is_valid(id) then vim.api.nvim_win_close(id,true) end end
  vim.fn.writefile({vim.json.encode({error=err or vim.NIL,passed=passed,layoutClears=changes,forcedRedraws=redraws})},report)
end
local steps={}
local function later(n)
  vim.defer_fn(function()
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
end
steps[2]=function()
  initial=marks();coordinates=slots()
  assert(#initial[1]==2 and #coordinates>10,"Expected two real math slots")
  assert(initial[1][1][4].virt_text[1][1]~=" [math] ","First formula must start inline to test popup-induced fallback")
  target=coordinates[1]
  vim.api.nvim_buf_clear_namespace=function(b,n,...)
    if b==buf and (n==ns or n==rows) then changes=changes+1 end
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
later(1)
