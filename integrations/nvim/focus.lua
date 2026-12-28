-- Markdown marker visibility is normally a per-line option in Neovim.
-- Keep the bundled parser (including injections, links, escapes and nesting),
-- and condition only its conceal/style captures on the focused source range.
local M = {}
local api, query = vim.api, vim.treesitter.query
local focused, installed, literal = {}, {}, {}
local elements = {
  emphasis=true, strong_emphasis=true, strikethrough=true, code_span=true,
  inline_link=true, image=true, full_reference_link=true, collapsed_reference_link=true,
  shortcut_link=true, entity_reference=true,
}

-- Tree-sitter ranges are zero-based UTF-8 byte positions with an exclusive end.
local function owner(node)
  while node and not elements[node:type()] do node=node:parent() end
  if not node then return end
  local r,c,z,d=node:range()
  -- The Markdown grammar parses ~~word~~ as two nested strike nodes.
  -- Treat adjacent *** or ___ delimiter runs as a single control too.
  local parent=node:parent()
  while parent do
    local t,p=node:type(),parent:type()
    if not ((t=="strikethrough" and p==t) or
        (t=="emphasis" and p=="strong_emphasis") or
        (t=="strong_emphasis" and p=="emphasis")) then break end
    local a,b,x,y=parent:range()
    local n=p=="strong_emphasis" and 2 or 1
    if a~=r or x~=z or b+n~=c or d+n~=y then break end
    c,d,node,parent=b,y,parent,parent:parent()
  end
  return {r,c,z,d,node:type()}
end

local function preview(match,_,buf)
  local span=focused[buf]
  local code=literal[buf]
  if not span and not code then return true end
  local _,nodes=next(match)
  local node=nodes and nodes[1]
  if not node then return true end
  local r,c,z,d=node:range()
  if code and code[r] then return false end
  if not span then return true end
  if z<span[1] or r>span[3] then return true end
  if span[5]=="block" then return false end
  -- Markdown may parse the [RGB] in a TeX command as a shortcut link.
  -- Reveal it with the command, keeping independent body spans collapsed.
  if span[5]=="native" then
    if span[6] and c>=span[6] and d<=span[7] then return true end
    return not (r==span[1] and z==span[3] and c>=span[2] and d<=span[4])
  end
  local target=owner(node)
  return not (target and target[1]==span[1] and target[2]==span[2] and
    target[3]==span[3] and target[4]==span[4])
end

local function install(lang)
  local files=query.get_files(lang,"highlights")
  local parts={}
  for _,file in ipairs(files) do parts[#parts+1]=table.concat(vim.fn.readfile(file),"\n") end
  local text=table.concat(parts,"\n")
  if not text:find("(#set! conceal ",1,true) then return false end
  if lang=="markdown" then
    -- Conceal_lines survives redraws until a buffer edit. Manage fence
    -- delimiters before layout, without touching Tree-sitter's namespace.
    local n
    text,n=text:gsub('%(#set! conceal ""%)%s*%(#set! conceal_lines ""%)','')
    if n==0 then return false end
  else
    text=text:gsub("%(#set! conceal ","(#lumen-conceal! conceal ")
    for _,kind in ipairs({"strong_emphasis","emphasis","code_span","strikethrough"}) do
      text=text:gsub("(%("..kind.."%) @markup%.[%w.]+[^\n]*)","(%1 (#lumen-preview?))")
    end
  end
  query.parse(lang,text) -- fail closed before replacing a working query
  query.set(lang,"highlights",text)
  return true
end

local function on_markdown()
  if installed.markdown_inline~=nil then return end
  query.add_predicate("lumen-preview?",preview,{force=true})
  query.add_directive("lumen-conceal!",function(match,id,buf,pred,metadata)
    if preview(match,id,buf) then metadata[pred[2]]=pred[3] end
  end,{force=true})
  for _,lang in ipairs({"markdown_inline","markdown"}) do
    local ok,result=pcall(install,lang)
    installed[lang]=ok and result
  end
end

function M.setup()
  -- bootstrap runs before LazyVim adds lib/nvim/parser to 'runtimepath'.
  -- Wait for the first Markdown buffer so both bundled parsers are available.
  if installed.hook then return end
  installed.hook=api.nvim_create_autocmd("FileType",{
    pattern="markdown",callback=on_markdown,once=true,
  })
  if vim.bo.filetype=="markdown" then on_markdown() end
end

local function invalidate(buf,span)
  if not span or not api.nvim_buf_is_loaded(buf) then return end
  local last=math.min(span[3]+1,api.nvim_buf_line_count(buf))
  if span[1]<last then
    api.nvim__redraw({buf=buf,range={span[1],last},flush=false})
  end
end

local function set(buf,span)
  local prev=focused[buf]
  if vim.deep_equal(prev,span) then return end
  focused[buf]=span
  invalidate(buf,prev)
  if not prev or not span or prev[1]~=span[1] or prev[3]~=span[3] then invalidate(buf,span) end
end

function M.clear(buf)
  literal[buf]=nil
  set(buf,nil)
end

function M.index(buf,blocks)
  if not blocks then literal[buf]=nil; return end
  local code
  for _,b in ipairs(blocks) do
    if b.kind=="fence" then
      code=code or {}
      for row=b.first+1,b.last-1 do code[row-1]=true end
    end
  end
  literal[buf]=code
end

function M.fence(buf,ns,b)
  local ids={}
  for _,row in ipairs({b.first-1,b.last-1}) do
    ids[#ids+1]=api.nvim_buf_set_extmark(buf,ns,row,0,{end_row=row,conceal_lines=""})
  end
  return {ids=ids,fence_end=b.last}
end

function M.markdown(buf)
  return installed.markdown_inline and vim.bo[buf].filetype=="markdown" and vim.b[buf].ts_highlight
end

local function markdown_at(buf,row,col)
  local span=owner(vim.treesitter.get_node({bufnr=buf,pos={row,col},ignore_injections=false}))
  if span and (row>span[1] or col>=span[2]) and (row<span[3] or col<span[4]) then return span end
end

-- Resolve once per viewport update, before changing any extmark. Single
-- vector blocks own their fallback spans. Otherwise prefer the smallest
-- element containing the cursor, including its opening and closing markers.
function M.choose(buf,cursor,blocks)
  local active,span
  local md=M.markdown(buf)
  if cursor then
    local row,col=cursor[1],cursor[2]+1
    for _,b in ipairs(blocks) do
      if row>=b.first and row<=b.last and not b.direct and b.format~="paragraph" then
        if not b.inline then
          active=b
          span={b.first-1,0,b.last-1,0,"block"}
          break
        elseif col>=b.start_col and col<=b.end_col and
            (not active or b.end_col-b.start_col<active.end_col-active.start_col) then
          active=b
          span={row-1,b.start_col-1,row-1,b.end_col,"native"}
          if b.kind=="style" then span[6],span[7]=b.body_start-1,b.body_end end
        end
      end
    end
    if md and (not active or active.kind=="style") then
      local ok,m=pcall(markdown_at,buf,row-1,col-1)
      if ok and m and (not active or (m[1]==row-1 and m[3]==row-1 and
          m[2]>=active.body_start-1 and m[4]<=active.body_end)) then
        span,active=m,nil
      end
    end
  end
  set(buf,md and span or nil)
  return active,md and span or nil
end

return M
