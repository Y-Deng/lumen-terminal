-- Window-local inline reservations. Padding participates in Neovim's own
-- layout, so cursor/mouse/menu coordinates and scrolling use the same grid.
local M = {}
local states = {}
local blank = vim.fn.nr2char(0xf8ff)
local function clear(s)
  if vim.api.nvim_buf_is_valid(s.buf) then vim.api.nvim_buf_clear_namespace(s.buf,s.ns,0,-1) end
end
function M.reset()
  for _,s in pairs(states) do clear(s) end
  states={}
end
function M.retain(wins)
  for win,s in pairs(states) do if not wins[win] then clear(s);states[win]=nil end end
end
function M.apply(win,buf,blocks,width,references)
  -- An adjacent reference expanding to its source can move a formula to
  -- another screen row without changing any formula's source or anchor.
  local inline,lines,seen,key={},{},{},{buf,width,references or ""}
  for _,b in ipairs(blocks) do if b.anchor then
    inline[#inline+1]=b
    -- Absolute buffer rows are identities, not array indices. A lone formula
    -- on row 38 (or 10001) otherwise creates a JSON-incompatible sparse array.
    if not seen[b.first] then
      lines[#lines+1]={b.first,vim.api.nvim_buf_get_lines(buf,b.first-1,b.first,false)[1]}
      seen[b.first]=true
    end
    key[#key+1]={b.first,b.start_col,b.end_col,b.anchor,b.columns,b.above or 0,b.extra}
  end end
  for _,option in ipairs({'wrap','linebreak','breakindent','breakindentopt','showbreak','list','listchars','conceallevel'}) do
    key[#key+1]=vim.wo[win][option]
  end
  key[#key+1]={vim.bo[buf].tabstop,vim.bo[buf].vartabstop,lines}
  local signature=vim.json.encode(key)
  local s=states[win]
  if s and s.buf==buf and s.signature==signature
    and vim.deep_equal(s.positions,vim.api.nvim_buf_get_extmarks(buf,s.ns,0,-1,{})) then return end
  if s then clear(s) end
  s={buf=buf,signature=signature,ns=vim.api.nvim_create_namespace('lumen.lineheight.'..win)}
  states[win]=s
  vim.api.nvim__ns_set(s.ns,{wins={win}})
  if #inline==0 then s.positions={};return end
  local pending,pending_rows={},{}
  local function virtual(line,col,cells)
    if cells<=0 then return end
    vim.api.nvim_buf_set_extmark(buf,s.ns,line-1,col,{virt_text={{string.rep(blank,cells),'LumenSlot'}},
      -- Lower priority precedes the formula's inline text at the same byte.
      virt_text_pos='inline',priority=3000,right_gravity=false})
  end
  local function rows(line,count,above)
    if count==0 then return end
    local v={};for _=1,count do v[#v+1]={{string.rep(blank,width),'LumenSlot'}} end
    vim.api.nvim_buf_set_extmark(buf,s.ns,line-1,0,{virt_lines=v,virt_lines_above=above})
  end
  local function height(line,vcol)
    return vim.api.nvim_win_text_height(win,{start_row=line-1,start_vcol=0,end_row=line-1,end_vcol=vcol}).all
  end
  local function boundary(line,n)
    if n==0 then return 0 end
    return vim.api.nvim_win_text_height(win,{start_row=line-1,start_vcol=0,end_row=line-1,
      end_vcol=1000000,max_height=n}).end_vcol
  end
  local groups,starts={},{}
  -- Keep an image's cell run together at a wrap edge. This is ordinary inline
  -- wrapping; the image remains between its preceding and following prose.
  for _,b in ipairs(inline) do
    local start=vim.fn.virtcol({b.first,b.start_col},true,win)[1]-1
    if vim.wo[win].wrap then
      local first=height(b.first,start+1)
      if height(b.first,start+b.columns)>first then
        local cells=boundary(b.first,first)-start
        virtual(b.first,b.start_col-1,cells)
      end
    end
  end
  for _,b in ipairs(inline) do
    -- The source delimiter is one ASCII cell. Its final virtual column includes
    -- both prefix padding and Neovim's continuation indent, unlike the first.
    local start=vim.fn.virtcol({b.first,b.start_col},true,win)[2]-1-b.columns
    starts[b.first]=starts[b.first] or {};starts[b.first][b.start_col]=start
    local index=vim.wo[win].wrap and height(b.first,start+1)-1 or 0
    groups[b.first]=groups[b.first] or {}
    local g=groups[b.first][index] or {above=0,below=0};groups[b.first][index]=g
    g.above=math.max(g.above,b.above or 0);g.below=math.max(g.below,b.extra)
  end
  for line,group in pairs(groups) do
    local total=vim.api.nvim_win_text_height(win,{start_row=line-1,start_vcol=0,end_row=line-1}).all
    local gaps={}
    for index,g in pairs(group) do
      gaps[index]=(gaps[index] or 0)+g.above
      gaps[index+1]=(gaps[index+1] or 0)+g.below
    end
    for at,count in pairs(gaps) do if count>0 then
      if at==0 then pending_rows[#pending_rows+1]={line,count,true}
      elseif at>=total or not vim.wo[win].wrap then pending_rows[#pending_rows+1]={line,count,false}
      else
        local vcol=boundary(line,at)
        local col=vim.fn.virtcol2col(win,line,vcol+1)
        -- The final wrapped row may be only partly filled. Its reported end
        -- is not its capacity. Continuation indent/showbreak consume cells
        -- before this source character, and must not be filled a second time.
        local first=vim.fn.virtcol({line,col},true,win)[1]-1
        local start=(starts[line] or {})[col] or first
        local indent=math.max(0,start-vcol)
        -- A double-width character may have left one unusable cell at the
        -- previous wrap edge. Single-width padding consumes it, so include it
        -- rather than leaving Neovim's '>' half-character marker in the gap.
        local spill=0
        if first>=vcol and col>1 then
          spill=math.max(0,vcol-vim.fn.virtcol({line,col-1},true,win)[2])
        end
        local capacity=math.max(1,width-indent)
        pending[#pending+1]={line,col-1,capacity*count+spill}
      end
    end end
  end
  for _,p in ipairs(pending) do virtual(p[1],p[2],p[3]) end
  for _,p in ipairs(pending_rows) do rows(p[1],p[2],p[3]) end
  s.positions=vim.api.nvim_buf_get_extmarks(buf,s.ns,0,-1,{})
end
return M
