-- Real composed grid, including separate window-local soft-wrap layouts.
local report=vim.g.lumen_lineheight_report or vim.env.LUMEN_NVIM_PROBE_REPORT
local buf=vim.api.nvim_get_current_buf()
local offset=vim.g.lumen_lineheight_offset or 36
local notify,warnings=vim.notify,0
vim.notify=function(message,...)
  if tostring(message):match('^Lumen:') then warnings=warnings+1 end
  return notify(message,...)
end
local layout=dofile(vim.env.LUMEN_HOME..'/integrations/nvim/windows.lua')
local passed,frames,steps,source,initial={},{},{}
local send=vim.api.nvim_ui_send
vim.api.nvim_ui_send=function(bytes)
  local payload=bytes:match('777;lumen;(.-)\7')
  if payload then frames[#frames+1]=vim.json.decode(vim.base64.decode(payload)) end
  return send(bytes)
end
local function eachwin(f)
  for _,win in ipairs(vim.api.nvim_tabpage_list_wins(0)) do
    if vim.api.nvim_win_get_buf(win)==buf then f(win) end
  end
end
local function check(label,expected)
  expected=expected or 5
  assert(warnings==0,label..': Lumen emitted '..warnings..' preview warnings')
  vim.cmd('redraw')
  local frame=assert(frames[#frames],label..': no rich frame')
  local anchors={};for _,i in ipairs(frame.items) do if i.anchor then anchors[i.anchor]=i end end
  assert(vim.tbl_count(anchors)==expected,label..': expected '..expected..' inline rasters')
  local details={}
  eachwin(function(win)
    local view
    for _,v in ipairs(layout.collect()) do
      if v.win==win then view=v end
    end
    if not view or #view.clips==0 then return end
    local left,right=view.text.col+1,view.text.col+view.text.width
    local top,bottom=view.text.row+1,view.text.row+view.text.height
    local found={}
    for row=top,bottom do for col=left,right do
      local code=vim.fn.screenchar(row,col);local item=anchors[code]
      if item and layout.exposed(view,row-1,col-1) then
        found[code]=true;details[#details+1]={row,col,code}
        for x=0,item.width-1 do if layout.exposed(view,row-1,col+x-1) then
          assert(vim.fn.screenchar(row,col+x)==code+x,label..': split formula') end end
        for y=-(item.above or 0),item.height-1 do if y~=0 and row+y>=top and row+y<=bottom then
          for x=0,item.width-1 do if layout.exposed(view,row+y-1,col+x-1) then
            assert(vim.fn.screenchar(row+y,col+x)==0xf8ff,
              label..': missing height reservation '..vim.inspect({row=row,col=col,dy=y,x=x,item=item})) end end
          -- Check the WHOLE extended row. It must not carry neighboring prose.
          for x=left,right do if layout.exposed(view,row+y-1,x-1) then
            local c=vim.fn.screenchar(row+y,x)
            -- LazyVim paints indentation guides into continuation whitespace.
            assert(c==0 or c==32 or c==0xf8ff or (x<left+12 and (c==62 or c==0x2502)),
              label..': prose in expanded row '..vim.inspect({row=row+y,col=x,code=c}))
          end end
        end end
      end
    end end
    -- Zen's underlying window is still partly visible at the edges. Only
    -- exposed cells belong to that view; the float's border is not prose.
    if #view.clips==1 and vim.deep_equal(view.clips[1],view.text) then
      assert(vim.tbl_count(found)==expected,label..': missing formula in window '..win..' '..vim.inspect(details))
    end
  end)
  assert(vim.deep_equal(source,vim.api.nvim_buf_get_lines(buf,0,-1,false)),label..': source changed')
  passed[#passed+1]=label
  return details
end
steps[1]=function()
  local width=vim.o.columns
  eachwin(function(win)
    vim.wo[win].number=false;vim.wo[win].relativenumber=false;vim.wo[win].signcolumn='no';vim.wo[win].foldcolumn='0'
    vim.wo[win].wrap=true;vim.wo[win].linebreak=true;vim.wo[win].breakindent=true
    vim.wo[win].showbreak='';vim.wo[win].breakindentopt=''
    vim.api.nvim_win_set_cursor(win,{1,0});width=math.min(width,vim.api.nvim_win_get_width(win))
  end)
  source={'LINE-HEIGHT',
    'LEFTA $\\frac{a+b}{c}$ RIGHTA '..string.rep('ordinary prose ',7),
    string.rep('x',math.max(1,width-4))..' $\\int_0^1 x\\,dx$ AFTERINT',
    '\t中文 LEFTB $\\frac{p+q}{r}$ RIGHTB '..string.rep('中文 words ',8),
    'REPEAT $\\frac{p+q}{r}$ middle '..string.rep('word ',math.floor(width/5))..'$\\frac{p+q}{r}$ LAST',
    'TAIL'}
  local padded={};for line=1,offset do padded[line]='% earlier paragraph '..line end
  vim.list_extend(padded,source);source=padded
  vim.api.nvim_buf_set_lines(buf,0,-1,false,source);vim.bo.filetype='tex';vim.bo.modified=false
  eachwin(function(win)
    vim.api.nvim_win_set_cursor(win,{offset+1,0})
    vim.api.nvim_win_call(win,function()vim.cmd('normal! zt')end)
  end)
end
steps[2]=function()initial=check('Tall formulas reserve complete inline rows, including wrap edges, tabs, Chinese and repeated occurrences')end
steps[3]=function()eachwin(function(win)vim.wo[win].linebreak=false end)end
steps[4]=function()check('Character wrapping preserves complete inline rasters and blank expanded rows')end
steps[5]=function()eachwin(function(win)vim.wo[win].linebreak=true;vim.wo[win].showbreak='>> ' end)end
steps[6]=function()check('Showbreak and continuation indentation preserve row-height reservations')end
steps[7]=function()eachwin(function(win)vim.wo[win].showbreak='' end);vim.api.nvim_win_set_cursor(0,{offset+2,9})end
steps[8]=function()check('Entering one formula reveals only that source environment',4);vim.api.nvim_win_set_cursor(0,{offset+1,0})end
steps[9]=function()
  assert(vim.deep_equal(initial,check('Leaving source restores exact inline grid positions')),'Reveal/collapse moved anchors')
  vim.api.nvim_buf_set_lines(buf,0,-1,false,source);vim.bo.modified=false
end
steps[10]=function()
  assert(vim.deep_equal(initial,check('Identical buffer replacement repairs shifted row extmarks')),'Replacement moved anchors')
  eachwin(function(win)vim.wo[win].wrap=false end)
end
steps[11]=function()
  assert(vim.deep_equal(source,vim.api.nvim_buf_get_lines(buf,0,-1,false)))
  eachwin(function(win)vim.wo[win].wrap=true end)
end
steps[12]=function()check('Restoring wrapping restores inline heights without source edits')end
steps[13]=function()
  eachwin(function(win)vim.api.nvim_win_call(win,function()vim.cmd('normal! 6'..string.char(5))end)end)
end
steps[14]=function()
  assert(vim.deep_equal(source,vim.api.nvim_buf_get_lines(buf,0,-1,false)))
  eachwin(function(win)vim.api.nvim_win_call(win,function()vim.cmd('normal! '..(offset+1)..'Gzt')end)end)
end
steps[15]=function()
  assert(vim.deep_equal(initial,check('Scroll away and back restores exact inline positions and heights')),'Scroll moved anchors')
end
local function later(n)
  vim.defer_fn(function()
    local ok,err=pcall(steps[n])
    if ok and n<#steps then later(n+1) else
      vim.api.nvim_ui_send=send;vim.notify=notify
      vim.fn.writefile({vim.json.encode({error=not ok and tostring(err) or vim.NIL,passed=passed,frames=#frames,
        offset=offset,previewWarnings=warnings})},report)
    end
  end,n==2 and 1800 or 450)
end
later(1)
