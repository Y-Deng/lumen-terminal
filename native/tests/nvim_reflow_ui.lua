-- Run inside the real TUI, not headless: screenchar must reflect Neovim's
-- conceal/wrap layout. Only a scratch fixture is edited, never the user's file.
local report_path = assert(vim.g.lumen_reflow_report)
local ns = vim.api.nvim_get_namespaces()["lumen.rich"]
local passed, original, initial, cells, buf = {}, nil, nil, nil, vim.api.nvim_get_current_buf()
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
  local out={}
  for row=1,vim.o.lines do for col=1,vim.o.columns do
    local code=vim.fn.screenchar(row,col)
    if code>=0xf0000 and code<0xff000 then out[#out+1]={row,col,code} end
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
later(1)
