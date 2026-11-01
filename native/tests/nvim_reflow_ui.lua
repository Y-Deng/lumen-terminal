-- Run inside the real TUI, not headless: screenchar must reflect Neovim's
-- conceal/wrap layout. Only a scratch fixture is edited, never the user's file.
local report_path = assert(vim.g.lumen_reflow_report)
local ns = vim.api.nvim_get_namespaces()["lumen.rich"]
local passed, original, initial, cells, buf = {}, nil, nil, nil, vim.api.nvim_get_current_buf()
local editor=vim.api.nvim_get_current_win()
local compact,sidebar,compact_cells
local function finish(err)
  vim.fn.writefile({vim.json.encode({passed=passed,error=err or vim.NIL})},report_path)
end
local function marks()
  return vim.api.nvim_buf_get_extmarks(buf,ns,0,-1,{details=true})
end
local function detached()
  local count=0
  for _,m in ipairs(marks()) do
    if m[4].virt_text and m[4].virt_text[1][1]==" [math] " then count=count+1 end
  end
  return count
end
local function slots()
  local out,codes={},{}
  -- The tabline's Nerd Font icons also occupy supplementary private use.
  -- Compare only the actual formula extmarks, never unrelated file icons.
  for _,mark in ipairs(marks()) do
    local text=mark[4].virt_text and mark[4].virt_text[1][1] or ''
    if text~=' [math] ' then
      for _,code in ipairs(vim.fn.str2list(text,true)) do codes[code]=true end
    end
  end
  for row=1,vim.o.lines do for col=1,vim.o.columns do
    local code=vim.fn.screenchar(row,col)
    if codes[code] then out[#out+1]={row,col,code} end
  end end
  return out
end
local steps={}
local function later(n)
  vim.defer_fn(function()
    local ok,err=pcall(steps[n])
    if not ok then finish(tostring(err)) elseif n<#steps then later(n+1) else finish() end
  end,650)
end
local source=[[$\alpha\qquad\beta\qquad\gamma\qquad\delta$]]
local prefix
steps[1]=function()
  local width=vim.o.columns
  for _,win in ipairs(vim.api.nvim_tabpage_list_wins(0)) do if vim.api.nvim_win_get_buf(win)==buf then
    vim.wo[win].number=false;vim.wo[win].relativenumber=false;vim.wo[win].signcolumn="no"
    vim.wo[win].foldcolumn="0";vim.wo[win].wrap=true;vim.wo[win].linebreak=false
    width=math.min(width,vim.api.nvim_win_get_width(win))
  end end
  prefix=string.rep("a",math.max(0,width-#source-5)).." "
  original={"CURSOR-REFLOW",prefix..source.." $\\beta+\\gamma$", "FOLLOWING-PROSE"}
  vim.api.nvim_buf_set_lines(buf,0,-1,false,original)
  vim.bo[buf].filetype="tex";vim.bo[buf].modified=false
  vim.api.nvim_win_set_cursor(0,{1,0})
end
steps[2]=function()
  assert(#marks()==2 and detached()==0,"Initial formula fixture must fit inline")
  initial=marks();cells=slots()
  vim.api.nvim_win_set_cursor(0,{2,#prefix+2})
end
steps[3]=function()
  assert(#marks()==1 and detached()==1,"Revealing long source must exercise wrapped fallback")
  passed[#passed+1]="Long revealed source reflows the following preview"
  vim.api.nvim_win_set_cursor(0,{1,0})
end
steps[4]=function()
  assert(#marks()==2 and detached()==0,"Leaving source left a stale detached preview; sidebar resize was required")
  local current=marks()
  for i,m in ipairs(current) do assert(m[4].virt_text[1][1]==initial[i][4].virt_text[1][1],"Raster anchor changed during reveal") end
  assert(vim.deep_equal(cells,slots()),"Real UI slot coordinates were not restored after conceal/reflow")
  assert(vim.deep_equal(original,vim.api.nvim_buf_get_lines(buf,0,-1,false)),"Source changed")
  passed[#passed+1]="Leaving source restores inline layout and cached anchors without a sidebar refresh"
end
steps[5]=function() vim.api.nvim_win_set_cursor(0,{2,#prefix+2}) end
steps[6]=function() vim.api.nvim_win_set_cursor(0,{1,0}) end
steps[7]=function()
  assert(detached()==0 and vim.deep_equal(cells,slots()),"Repeated reveal accumulated stale placements")
  assert(vim.deep_equal(original,vim.api.nvim_buf_get_lines(buf,0,-1,false)),"Fixture source changed")
  passed[#passed+1]="Repeated reveal preserves source and exact terminal-cell positions"
end
local function compact_check(label)
  assert(#marks()==3 and detached()==0,label..': compact subscripts moved below the paragraph')
  local anchors={}
  for _,m in ipairs(marks()) do
    local anchor=vim.fn.char2nr(m[4].virt_text[1][1])
    assert(not anchors[anchor],label..': repeated formulas share a layout identity')
    anchors[anchor]=true
  end
  local visible={}
  for _,cell in ipairs(slots()) do visible[cell[3]-cell[3]%128]=true end
  for anchor in pairs(anchors) do assert(visible[anchor],label..': missing slot in actual composed grid') end
  assert(vim.deep_equal(compact,vim.api.nvim_buf_get_lines(buf,0,-1,false)),label..': source changed')
end
steps[8]=function()
  compact={'COMPACT-SUBSCRIPTS',
    'The joint fit constrains $D_L$, $D_g$, and $D_g$; '..string.rep('neighboring prose remains readable. ',8),
    'FOLLOWING-PROSE'}
  vim.api.nvim_buf_set_lines(buf,0,-1,false,compact);vim.bo[buf].modified=false
  vim.api.nvim_win_set_cursor(editor,{1,0})
end
steps[9]=function()
  compact_check('wrapped paragraph');compact_cells=slots()
  passed[#passed+1]='Repeated compact D_g stays inline at unchanged em with independent occurrence anchors'
  vim.api.nvim_set_current_win(editor)
  if vim.api.nvim_win_get_config(editor).relative~='' then
    -- :vnew inside a floating window converts that window into a normal split
    -- and exits Snacks Zen. Use a non-entering sidebar float in this mode.
    local sidebuf=vim.api.nvim_create_buf(false,true)
    sidebar=vim.api.nvim_open_win(sidebuf,false,{relative='editor',row=1,col=0,width=20,height=10,zindex=200})
  else
    vim.cmd('topleft 20vnew');sidebar=vim.api.nvim_get_current_win()
  end
  local sidebuf=vim.api.nvim_win_get_buf(sidebar)
  vim.bo[sidebuf].buftype='nofile';vim.api.nvim_buf_set_lines(sidebuf,0,-1,false,{'FILES','main.tex','sections/'})
  vim.api.nvim_set_current_win(editor)
end
steps[10]=function()
  compact_check('sidebar open')
  vim.fn.writefile({vim.json.encode({anchors=3})},(report_path:gsub('%.json$','-compact.json')))
end
steps[11]=function()
  vim.api.nvim_win_close(sidebar,true);sidebar=nil
end
steps[12]=function()
  compact_check('sidebar closed')
  assert(vim.deep_equal(compact_cells,slots()),'Sidebar closing left stale compact formula positions: '..vim.inspect({before=compact_cells,after=slots()}))
  passed[#passed+1]='Sidebar open/close preserves compact previews and restores exact cell coordinates'
  -- A tall copy on an unwrapped line is safe; another copy in wrapped prose
  -- must fall back independently, without relocating the first occurrence.
  compact={'INDEPENDENT-OCCURRENCES','$\\frac{a+b}{c}$',
    '$\\frac{a+b}{c}$ '..string.rep('wrapped following prose ',20),'TAIL'}
  vim.api.nvim_buf_set_lines(buf,0,-1,false,compact);vim.bo[buf].modified=false
end
steps[13]=function()
  local current=marks()
  assert(#current==2 and detached()==1,'One unsafe copy moved the safe occurrence too')
  assert(current[1][4].virt_text[1][1]~=' [math] ' and current[2][4].virt_text[1][1]==' [math] ',
    'Fallback belongs to the wrong occurrence')
  assert(vim.deep_equal(compact,vim.api.nvim_buf_get_lines(buf,0,-1,false)),'Source changed')
  passed[#passed+1]='Tall wrapped copy does not detach an independent safe copy of the same formula'
  vim.api.nvim_buf_set_lines(buf,0,-1,false,original);vim.bo[buf].modified=false
  vim.api.nvim_win_set_cursor(editor,{1,0})
end
steps[14]=function()
  assert(#marks()==2 and detached()==0,'Original inline layout not restored')
end
later(1)
