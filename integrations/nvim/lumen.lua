-- Lumen Iced: private local media IDs and native math over OSC 777.
-- Media previews use local files; an explicitly enabled TikZ buffer can use TeX.
local M = {}
local media = dofile(vim.fs.joinpath(vim.fs.dirname(debug.getinfo(1, "S").source:sub(2)), "media.lua"))
local math_renderer = dofile(vim.fs.joinpath(vim.fs.dirname(debug.getinfo(1, "S").source:sub(2)), "math.lua"))
media.reclaim_math = math_renderer.reclaim
math_renderer.reclaim_media = media.reclaim
local window_layout = dofile(vim.fs.joinpath(vim.fs.dirname(debug.getinfo(1, "S").source:sub(2)), "windows.lua"))
local tex = dofile(vim.fs.joinpath(vim.fs.dirname(debug.getinfo(1, "S").source:sub(2)), "tex.lua"))
local tikz = dofile(vim.fs.joinpath(vim.fs.dirname(debug.getinfo(1, "S").source:sub(2)), "tikz.lua"))
local project = dofile(vim.fs.joinpath(vim.fs.dirname(debug.getinfo(1, "S").source:sub(2)), "project.lua"))
local lineheight = dofile(vim.fs.joinpath(vim.fs.dirname(debug.getinfo(1, "S").source:sub(2)), "lineheight.lua"))
local markdown = dofile(vim.fs.joinpath(vim.fs.dirname(debug.getinfo(1, "S").source:sub(2)), "markdown.lua"))
local root_dir=vim.fs.dirname(debug.getinfo(1,"S").source:sub(2))
local rune_vectors = math_renderer.vector_helper() ~= nil
local focus = rune_vectors and dofile(vim.fs.joinpath(root_dir,"focus.lua"))
local styles = rune_vectors and dofile(vim.fs.joinpath(root_dir,"styles.lua"))
local ns = vim.api.nvim_create_namespace("lumen.rich")
local row_ns = vim.api.nvim_create_namespace("lumen.rows")
local error_ns = vim.api.nvim_create_namespace("lumen.errors")
local MAX_ITEMS = 256
local state = { enabled = false, pending = false, buffers = {}, last = nil, windows = {}, probes = {} }
local options = { math_rows = 5, inline_rows = 0, image_rows = 8, debounce = 16 }
local slots,slot_clock,next_slot={ },0,0
-- Raster caches are shared by source, but layout belongs to each occurrence.
-- Otherwise a wrapped D_g would also detach every other D_g in the document.
local function placement_anchor(buf, key)
  key=tostring(buf)..":"..key
  local slot=slots[key]
  if not slot then
    local used,oldest,age={},nil,math.huge
    for k,s in pairs(slots) do
      used[s.anchor]=true
      if s.seen<slot_clock and s.seen<age then oldest,age=k,s.seen end
    end
    local anchor
    for _=1,480 do
      local candidate=0xf0000+next_slot*128;next_slot=(next_slot+1)%480
      if not used[candidate] then anchor=candidate;break end
    end
    if not anchor and oldest then anchor=slots[oldest].anchor;slots[oldest]=nil end
    assert(anchor,"Visible formula placement capacity exceeded")
    slot={anchor=anchor};slots[key]=slot
  end
  slot.seen=slot_clock
  return slot.anchor
end

-- Native images own formula layout. Built-in tex.vim's Unicode conceal can
-- otherwise survive inside an extmark's conceal span and duplicate the formula.
-- Keep syntax colors and our measured inline slots; do NOT set conceallevel=0.
function M.configure_syntax()
  if vim.env.TERM_PROGRAM ~= "LumenIced" then return end
  if focus then focus.setup() end
  -- tex.vim uses upper-case S as an inverted flag for special-character conceal.
  -- No a/b/d/m/g/s flags: no accents, style/delimiter hiding, math, Greek or scripts.
  vim.g.tex_conceal = "S"
  local function reload(buf)
    if not vim.api.nvim_buf_is_valid(buf) or not vim.api.nvim_buf_is_loaded(buf) then return end
    local syntax = vim.bo[buf].syntax
    if syntax ~= "tex" and syntax ~= "plaintex" then return end
    vim.g.tex_conceal = "S"
    vim.api.nvim_buf_call(buf, function()
      vim.cmd("syntax clear")
      vim.b.current_syntax = nil
      vim.cmd("runtime! syntax/" .. syntax .. ".vim")
    end)
  end
  local group = vim.api.nvim_create_augroup("LumenImageOnlySyntax", {clear=true})
  vim.api.nvim_create_autocmd("Syntax", {group=group,pattern={"tex","plaintex"},callback=function(a)
    vim.g.tex_conceal = "S"
    -- Run after the built-in Syntax loader, regardless of registration order.
    vim.schedule(function() reload(a.buf) end)
  end})
  -- Covers the initial file already loaded before VimEnter, including an
  -- existing isolated user profile. Never rewrites that profile on disk.
  for _,buf in ipairs(vim.api.nvim_list_bufs()) do reload(buf) end
end

local function object_info(buf, block)
  -- Only reuse bounded metadata within this exact buffer revision. A block
  -- can cross several screens while a wheel gesture is still in progress.
  local cached = state.buffers[buf]
  local id = block.key .. ":" .. (block.format or block.kind)
  if cached and cached.objects and cached.objects[id] and not block.direct then
    return cached.objects[id]
  end
  local name = vim.api.nvim_buf_get_name(buf)
  local kind = block.tikz and "tikz" or block.format or block.kind
  local source = block.source
  if block.kind == "image" and not block.tikz then
    source = block.path or name
    if source:lower():match("%.pdf$") then kind = "pdf" end
  elseif not block.inline then
    -- Preserve the original delimiters, labels, comments and table syntax.
    local from = vim.api.nvim_buf_get_offset(buf, block.first - 1)
    local to = vim.api.nvim_buf_get_offset(buf, block.last)
    if to - from > 65536 then return nil end
    source = table.concat(vim.api.nvim_buf_get_lines(buf, block.first-1, block.last, false), "\n")
  end
  if not source or #source > 65536 or source:find('%z') or source:find('\27',1,true) then return nil end
  local object={kind=kind,source=source,origin=vim.fn.fnamemodify(name,":t")..":"..block.first}
  if cached and cached.objects and not block.direct and #source<=4096 then
    if cached.object_count>=256 then cached.objects={};cached.object_count=0 end
    cached.objects[id]=object;cached.object_count=cached.object_count+1
  end
  return object
end

local function emit(items, force)
  local images, seen, budget, accepted = {}, {}, 0, {}
  local metadata_bytes = 0
  for _, item in ipairs(items) do
    if item.object then
      local bytes = #vim.json.encode(item.object)
      if metadata_bytes + bytes > 512*1024 then item.object=nil
      else metadata_bytes = metadata_bytes + bytes end
    end
    if item.source then
      local key = item.source
      if not seen[key] and #images < MAX_ITEMS and budget + #key <= 3 * 1024 * 1024 then
        images[#images + 1] = key; seen[key] = #images; budget = budget + #key
      end
      if seen[key] then item.image = seen[key] - 1; item.source = ""; accepted[#accepted + 1] = item end
    else accepted[#accepted + 1] = item end
  end
  local normal = vim.api.nvim_get_hl(0, { name = "Normal", link = false })
  local frame = { v = 3, owner = "editor", cols = vim.o.columns, rows = vim.o.lines,
    background = normal.bg and string.format("#%06x", normal.bg) or "#14181b",
    foreground = normal.fg and string.format("#%06x", normal.fg) or "#d6dedc", items = accepted, images = images }
  local encoded = vim.base64.encode(vim.json.encode(frame))
  if #encoded > 6 * 1024 * 1024 then return end
  -- Identical cursor-only frames do not invalidate cached raster handles.
  if force or encoded ~= state.last then
    -- The UI process owns the terminal stream. stdio writes race its redraws,
    -- especially for JPEG payloads larger than a pipe buffer (Neovim >= 0.12).
    vim.api.nvim_ui_send("\27]777;lumen;" .. encoded .. "\7")
    state.last = encoded
  end
end

function M.expanded_math(source)
  -- This chooses typesetting style, NOT the font size or reserved line count.
  -- Fractions keep full-size numerators; all styles share one logical em.
  for _, command in ipairs({ "frac", "dfrac", "tfrac", "int", "iint", "iiint", "oint", "sum", "prod", "begin", "displaystyle" }) do
    if source:find("\\" .. command .. "%f[^%a]") then return true end
  end
  return false
end

function M.install_image_reader()
  media.install(M.refresh)
  -- Overlap decoder startup with the initial editor redraw. Look at a
  -- bounded prefix only, and never read a referenced file during warm-up.
  vim.api.nvim_create_autocmd("BufReadPost", {
    pattern={"*.md","*.markdown","*.tex","*.ltx"},
    callback=function(a)
      if not vim.env.LUMEN_MEDIA_DIR or vim.fn.has("win32")==0 then return end
      local count=math.min(80,vim.api.nvim_buf_line_count(a.buf))
      if vim.api.nvim_buf_get_offset(a.buf,count)>65536 then return end
      local text=table.concat(vim.api.nvim_buf_get_lines(a.buf,0,count,false),"\n")
      if text:find("[$#|]") or text:find("\\[%(%[]") or text:find("\\begin{") then math_renderer.prime() end
      if text:find("![",1,true) or text:find("\\includegraphics",1,true) then media.prime() end
    end,
  })
end

local function escaped(line, pos)
  local n = 0
  while pos > 1 and line:sub(pos - 1, pos - 1) == "\\" do n = n + 1; pos = pos - 1 end
  return n % 2 == 1
end

-- Byte columns are intentional: screenpos() accepts UTF-8 byte indices.
local function inline_math(line, row, blocks)
  local pos = 1
  while pos <= #line do
    pos = line:find("[$`\\]",pos)
    if not pos then return end
    local ch = line:sub(pos, pos)
    if ch == "`" and not escaped(line, pos) then
      local ticks = line:match("^`+", pos)
      local close = line:find(ticks, pos + #ticks, true)
      pos = close and close + #ticks or #line + 1
    elseif not escaped(line, pos) and (ch == "$" or line:sub(pos, pos + 1) == "\\(") then
      local dollar = ch == "$"
      local size = dollar and 1 or 2
      local closing = dollar and "$" or "\\)"
      local start = pos + size
      local finish = line:find(closing, start, true)
      while finish and escaped(line, finish) do finish = line:find(closing, finish + size, true) end
      local source = finish and line:sub(start, finish - 1) or ""
      -- No $$, whitespace delimiters, or currency-only pairs such as $5 and $10.
      if finish and #source > 0 and #source <= 4096 and not source:find("$", 1, true)
        and (not dollar or (not source:match("^%s") and not source:match("%s$")
          and not line:sub(finish + 1, finish + 1):match("%d") and line:sub(pos - 1, pos - 1) ~= "$"
          and line:sub(finish + 1, finish + 1) ~= "$")) then
        blocks[#blocks + 1] = { first = row, last = row, kind = "math", source = source,
          inline = true, start_col = pos, end_col = finish + size - 1, extra = 0 }
        pos = finish + size
      else pos = pos + size end
    else pos = pos + 1 end
  end
end

function M.scan_lines(lines,filetype,inline_styles)
  if filetype=='tex' or filetype=='plaintex' then return tex.scan(lines,inline_math) end
  local blocks, i, fence, fence_tikz, fence_first = {}, 1, nil, nil, nil
  while i <= #lines do
    local line = lines[i]
    local single = line:match("^%s*%$%$(.-)%$%$%s*$")
    local opener = vim.trim(line)
    local marker = line:match("^%s*(```+)") or line:match("^%s*(~~~+)")
    local md_table = not fence and filetype=='markdown' and line:find("|",1,true) and markdown.table_at(lines,i)
    local md_heading = not fence and filetype=='markdown' and markdown.heading(line,i)
    if fence then
      if marker and marker:sub(1, 1) == fence:sub(1, 1) and #marker >= #fence and opener == marker then
        if fence_tikz then
          local body = table.concat(lines, "\n", fence_tikz + 1, i - 1)
          if not body:match("\\begin%s*{tikzpicture}") then
            body = "\\begin{tikzpicture}\n" .. body .. "\n\\end{tikzpicture}"
          end
          blocks[#blocks + 1] = { first = fence_tikz, last = i, kind = "image", tikz = body, libraries = "" }
        elseif inline_styles then
          blocks[#blocks+1]={first=fence_first,last=i,kind="fence"}
        end
        fence, fence_tikz, fence_first = nil, nil, nil
      end
    elseif marker then
      fence,fence_first = marker,i
      if filetype == "markdown" and opener:sub(#marker + 1):match("^%s*tikz%s*$") then fence_tikz = i end
    elseif md_table then
      blocks[#blocks+1]=md_table;i=md_table.last
    elseif md_heading then
      blocks[#blocks+1]=md_heading
    elseif single and #single > 0 and #single <= 4096 then
      blocks[#blocks + 1] = { first = i, last = i, kind = "math", source = single }
    elseif opener == "$$" or opener == "\\[" then
      local closer = opener == "$$" and "$$" or "\\]"
      local ending = i + 1
      while ending <= #lines and ending - i <= 30 and vim.trim(lines[ending]) ~= closer do ending = ending + 1 end
      if ending <= #lines and vim.trim(lines[ending]) == closer then
        local parts = {}
        for row = i + 1, ending - 1 do parts[#parts + 1] = lines[row] end
        local source = table.concat(parts, "\n")
        if #source > 0 and #source <= 4096 then blocks[#blocks + 1] = { first = i, last = ending, kind = "math", source = source } end
        i = ending
      end
    elseif line:match("^%s*!%[.-%]%((.-)%)%s*$") then
      local path = line:match("^%s*!%[.-%]%((.-)%)%s*$")
      path = path:match("^<(.*)>$") or path
      blocks[#blocks + 1] = { first = i, last = i, kind = "image", path = path }
    else
      local first=#blocks+1
      inline_math(line, i, blocks)
      if inline_styles then inline_styles.scan(line,i,blocks,first,true) end
    end
    i = i + 1
  end
  return blocks
end

local function restore_windows()
  for win, saved in pairs(state.windows) do
    if vim.api.nvim_win_is_valid(win) then
      vim.wo[win].conceallevel = saved.level
      vim.wo[win].concealcursor = saved.cursor
    end
  end
  state.windows = {}
end

local function clear_marks(keep_rows)
  lineheight.reset()
  for buf, cached in pairs(state.buffers) do
    if focus then focus.clear(buf) end
    if vim.api.nvim_buf_is_valid(buf) then
      vim.api.nvim_buf_clear_namespace(buf, ns, 0, -1)
      if not keep_rows then vim.api.nvim_buf_clear_namespace(buf,row_ns,0,-1) end
      if not keep_rows then vim.diagnostic.reset(error_ns,buf); cached.error_signature=nil end
    end
    cached.signature = nil
    cached.inline_marks = nil
    if not keep_rows then cached.reserved=nil end
  end
end

local function mark_positions(buf)
  local out={}
  for _,namespace in ipairs({ns,row_ns}) do
    local positions={}
    for _,mark in ipairs(vim.api.nvim_buf_get_extmarks(buf,namespace,0,-1,{details=true})) do
      positions[#positions+1]={mark[1],mark[2],mark[3],mark[4].end_row or -1,mark[4].end_col or -1}
    end
    out[#out+1]=positions
  end
  return out
end

-- Scan only the pages that could intersect a viewport or its near-cache.
-- Keep the parser's order (also for split windows and multi-page blocks).
local function index_blocks(raw)
  local index={}
  for id,b in ipairs(raw) do
    local last=b.last+(b.kind=="image" and 1 or 0)
    for page=math.floor(b.first/64),math.floor(last/64) do
      local bucket=index[page] or {}
      bucket[#bucket+1]=id
      index[page]=bucket
    end
  end
  return index
end

local function in_range(cached,ranges)
  if #cached.raw<=128 then return cached.raw end
  -- For one window, page buckets are already ordered by source position.
  -- Adjacent pages can share one long environment. Reuse the page union
  -- until a boundary is crossed, but still filter against live line numbers.
  if #ranges==1 then
    local top,bottom=ranges[1][1],ranges[1][2]
    local margin=state.scrolling and 0 or bottom-top+1
    local first,last=math.floor((top-margin)/64),math.floor((bottom+margin)/64)
    local hit=cached.page
    if hit and hit.first==first and hit.last==last then return hit.blocks end
    local blocks,seen={},{}
    for page=first,last do
      for _,id in ipairs(cached.index[page] or {}) do
        if not seen[id] then blocks[#blocks+1]=cached.raw[id];seen[id]=true end
      end
    end
    cached.page={first=first,last=last,blocks=blocks}
    return blocks
  end
  local ids,seen,pages={},{},{}
  for _,range in ipairs(ranges) do
    local span=range[2]-range[1]+1
    for page=math.floor((range[1]-span)/64),math.floor((range[2]+span)/64) do
      if not pages[page] then
        pages[page]=true
        for _,id in ipairs(cached.index[page] or {}) do
          if not seen[id] then ids[#ids+1]=id;seen[id]=true end
        end
      end
    end
  end
  table.sort(ids)
  for i,id in ipairs(ids) do ids[i]=cached.raw[id] end
  return ids
end

-- A chart leaving the viewport must not remove seven rows immediately
-- behind the wheel. Retain only its height, never a raster or a stale anchor.
-- A visible, edited or failed block always uses the latest measurement.
local function sync_rows(buf,cached,ranges,below,above)
  local layout=cached.reserved
  if not layout or layout.cols~=vim.o.columns or layout.geometry~=cached.geometry then
    vim.api.nvim_buf_clear_namespace(buf,row_ns,0,-1)
    layout={cols=vim.o.columns,geometry=cached.geometry,below={},above={}}
    cached.reserved=layout
  end
  layout.retained=false
  local function retain(row)
    local near=false
    for _,r in ipairs(ranges) do
      if row>=r[1]-1 and row<=r[2] then return false end
      if row>=r[1]-vim.o.lines*2 and row<=r[2]+vim.o.lines*2 then near=true end
    end
    if near then layout.retained=true end
    return near
  end
  local blank=string.rep(vim.fn.nr2char(0xf8ff),vim.o.columns)
  local function sync(marks,wanted,before)
    for row,entry in pairs(marks) do
      if wanted[row]~=entry.count and (wanted[row]~=nil or not retain(row)) then
        vim.api.nvim_buf_del_extmark(buf,row_ns,entry.id)
        marks[row]=nil
      end
    end
    for row,count in pairs(wanted) do
      if count>0 and not marks[row] then
        local v={}
        for _=1,count do v[#v+1]={{blank,"LumenSlot"}} end
        local id=vim.api.nvim_buf_set_extmark(buf,row_ns,row-1,0,{virt_lines=v,virt_lines_above=before,strict=false})
        marks[row]={count=count,id=id}
      end
    end
  end
  sync(layout.below,below,false)
  sync(layout.above,above,true)
end

-- Vector support and whole-paragraph composition are independent. The latter
-- changes font metrics and wrapping, so it requires an explicit opt-in.
local tex_prose = rune_vectors and dofile(vim.fs.joinpath(root_dir, "tex_prose.lua"))
local protected_tex={verbatim=true,Verbatim=true,lstlisting=true,minted=true,comment=true,figure=true,
  table=true,tabular=true,tikzpicture=true,align=true,gather=true,multline=true,eqnarray=true,
  equation=true,displaymath=true}
local function prose_enabled(buf)
  local enabled=vim.b[buf].lumen_prose
  if enabled==nil then enabled=vim.g.lumen_prose end
  return rune_vectors and (enabled==true or enabled==1)
end
local function paragraph_source(text,width)
  -- The speculative and measured passes must generate identical cache keys.
  return '{"text":'..vim.json.encode(text)..',"width":'..(width*9-12)..'}'
end
function M.prose_blocks(lines,kind,raw,buf)
  if kind~="markdown" and kind~="tex" and kind~="plaintex" then return raw end
  local is_tex=kind~="markdown" and tex_prose
  local occupied, fence, code = {}
  for _,item in ipairs(raw) do
    if not item.inline then for i=item.first,item.last do occupied[i]=true end end
  end
  local out,j={},1
  for i,line in ipairs(lines) do
    local opener = line:match("^%s*(```+)") or line:match("^%s*(~~~+)")
    local env=line:match("^%s*\\begin%s*{([%w%*]+)}")
    if code then
      if line:find("\\end%s*{"..code.."}") then code=nil end
    elseif opener and not is_tex then
      if not fence then fence=opener
      elseif opener:sub(1,1)==fence:sub(1,1) and #opener>=#fence and vim.trim(line)==opener then fence=nil end
    elseif not fence and env and protected_tex[env:gsub('%*$','')] then
      local pattern=env:gsub('%*','%%*')
      if not line:find("\\end%s*{"..pattern.."}") then code=pattern end
    elseif is_tex then
      if not occupied[i] then
        local preview=tex_prose.line(line,i,raw,j,buf)
        if preview then out[#out+1]=preview end
      end
    elseif not fence and not occupied[i] and #line>=6 and #line<=4096
      and not line:find("^%s") and not line:find("^[%#%->%+*|\\%%]") and not line:find("^%d+[%.%)]%s")
      and not line:find("[%[%]`|\t]") and not line:find("https?://") then
      local rest = line:gsub("%$[^%$]+%$",""):gsub("\\%((.-)\\%)","")
      if not rest:find("[\\%$]") and (kind=="markdown" or not rest:find("[{}%%]"))
        and rest:find("[%a\128-\255]") then
        out[#out+1]={first=i,last=i,kind="math",format="paragraph",source=line}
      end
    end
    while raw[j] and raw[j].first==i do out[#out+1]=raw[j];j=j+1 end
  end
  return out
end

-- Use the same policy for first-view warmup and normal redraw. In the default
-- mode plain lines never produce a paragraph request, even on a cache miss.
function M.preview_blocks(lines,kind,buf)
  if prose_enabled(buf) then
    return M.prose_blocks(lines,kind,M.scan_lines(lines,kind),buf)
  end
  if tex_prose and (kind=='tex' or kind=='plaintex') then
    return tex.scan(lines,function(line,row,raw)
      local first=#raw+1
      -- Do not parse styles or math from a literal \verb fragment.
      if line:find("\\verb%f[^%a]") then
        line=line:gsub("(\\verb%*?([^%a%s]).-%2)",function(lit) return string.rep("\1",#lit) end)
      end
      inline_math(line,row,raw)
      tex_prose.modules(line,row,raw,first,buf,line~=lines[row])
      styles.scan(line,row,raw,first,false)
    end)
  end
  return M.scan_lines(lines,kind,kind=="markdown" and styles)
end

local function reading_start(block,cursor,mode)
  return block.tex_prose and block.format=="paragraph" and mode=="n" and cursor[2]<=block.indent
    and not (block.starts_in_math and cursor[2]==block.indent)
end

local function blocks_for(buf, ranges, foreground, limit, requests, nearby)
  local tick = vim.api.nvim_buf_get_changedtick(buf)
  local name, filetype = vim.api.nvim_buf_get_name(buf), vim.bo[buf].filetype
  local viewer = media.viewer(buf)
  local cached = state.buffers[buf]
  if not cached or cached.tick ~= tick or cached.name ~= name or cached.filetype ~= filetype then
    if vim.api.nvim_buf_line_count(buf) > 20000 or vim.api.nvim_buf_get_offset(buf, vim.api.nvim_buf_line_count(buf)) > 2097152 then
      if focus then focus.clear(buf) end
      vim.api.nvim_buf_clear_namespace(buf,ns,0,-1); vim.api.nvim_buf_clear_namespace(buf,row_ns,0,-1)
      state.buffers[buf]=nil; return {}, 0
    end
    local raw = {}
    if not viewer then
      local lines = vim.api.nvim_buf_get_lines(buf,0,-1,false)
      local kind = filetype == "plaintex" and "plaintex"
        or (filetype == "tex" or name:lower():match("%.tex$")) and "tex" or filetype
      raw = M.preview_blocks(lines,kind,buf)
      if focus then focus.index(buf,kind=="markdown" and raw or nil) end
    end
    -- Typing before a completion menu changes changedtick, not necessarily the
    -- formula layout. Keep the effective-layout signature and stable extmarks.
    cached = cached or {}
    -- Whole-buffer replacement or typing at a conceal boundary can move marks
    -- even when the parsed math is identical. Never reuse a stale mark range.
    if (cached.positions and not vim.deep_equal(cached.positions,mark_positions(buf)))
      or (cached.reserved and cached.reserved.retained) then
      cached.reserved=nil
      cached.signature=nil
    end
    cached.index=#raw>128 and index_blocks(raw) or nil
    cached.page=nil
    cached.objects={};cached.object_count=0
    cached.image_paths={}
    cached.project_root=nil
    cached.tick=tick; cached.name=name; cached.filetype=filetype; cached.raw=raw
    state.buffers[buf] = cached
  end
  local function visible(block)
    local near = false
    for _, range in ipairs(ranges) do
      local last = block.last + (block.kind == "image" and 1 or 0)
      if last >= range[1] and block.first <= range[2] then return true end
      local span = range[2]-range[1]+1
      if last >= range[1]-span and block.first <= range[2]+span then near = true end
    end
    if near and not state.scrolling and block.kind == "math" and block.format~="paragraph" and block.source and not block.error then
      math_renderer.mark_near(nearby, block.source, block.ink or foreground,
        block.inline == true and not M.expanded_math(block.source), block.format)
    end
    return false
  end
  local cursor = vim.api.nvim_get_current_buf() == buf and vim.api.nvim_win_get_cursor(0) or nil
  local mode = cursor and vim.api.nvim_get_mode().mode
  local selection = (mode=="v" or mode=="V" or mode=="\22") and vim.fn.line("v")
  local candidates=viewer and {media.block(buf)} or in_range(cached,ranges)
  local active,markers
  if focus then active,markers=focus.choose(buf,cursor,candidates) end
  cached.editing_inline=active and active.inline
  local function editing(block)
    if focus and block.format~="paragraph" then return block==active end
    -- Preserve the opt-in reader's caret in the paragraph margin.
    if block.tex_prose and selection then
      return block.first>=math.min(selection,cursor[1]) and block.first<=math.max(selection,cursor[1])
    end
    if reading_start(block,cursor,mode) then return false end
    return cursor and cursor[1] >= (block.edit_first or block.first) and cursor[1] <= (block.edit_last or block.last)
      and (not block.inline or (cursor[2]+1 >= block.start_col and cursor[2]+1 <= block.end_col))
  end
  -- Record geometry on the very first frame too. Otherwise the first cursor
  -- move looks like a resize and needlessly replaces every existing mark.
  local widths={}
  for _,range in ipairs(ranges) do widths[#widths+1]=range[3] or 128 end
  table.sort(widths)
  local geometry=table.concat(widths,":")
  if cached.geometry~=geometry then cached.geometry=geometry;cached.signature=nil end
  local prose_width=math.min(450,widths[1] or 128)
  local available=math.min(128,prose_width)
  local composed={}
  local inline_marks, references, slot_rows = {}, {}, {}
  local usable, extra_rows, above_rows, signature, image_count, selected, diagnostics = {}, {}, {}, {}, 0, 0, {}
  local directory, root
  local reader_images={}
  local function resolve_local(path, dir)
    local found, err = media.resolve(path, dir, root)
    if not found and root and root ~= project.canonical(dir) then found = media.resolve(path, root) end
    return found, found == nil and err or nil
  end
  local function problem(block, message)
    diagnostics[#diagnostics+1]={lnum=block.first-1,col=math.max(0,(block.start_col or 1)-1),
      severity=vim.diagnostic.severity.WARN,source="Lumen",message=tostring(message):gsub("%c"," "):sub(1,1000)}
  end
  if active and active.format=="heading" then composed[active.first]=true end
  for _, raw in ipairs(candidates) do
    if raw.kind=="fence" then
      if focus.markdown(buf) and visible(raw) and not editing(raw) then
        local key=raw.first..":fence"
        signature[#signature+1]=key..":"..raw.last
        inline_marks[key]=raw
      end
    elseif raw.kind=="reference" or raw.kind=="style" then
      if visible(raw) and not editing(raw) and #references<MAX_ITEMS then
        local key=raw.first..":"..raw.start_col
        local entry=key..":"..raw.end_col..":"..(raw.label or table.concat({raw.style,raw.body_start,raw.body_end},":"))
        references[#references+1]={row=raw.first,key=entry}
        signature[#signature+1]=entry
        inline_marks[key]=raw
      end
    elseif not (raw.inline and composed[raw.first]) and visible(raw)
      and not (raw.tex_prose and raw.format=="heading" and editing(raw))
      and (raw.format~="paragraph" or (not editing(raw) and prose_width>=16)) then
      -- Only top-level layout fields change. Never mutate the indexed source.
      local block = vim.tbl_extend("force", {}, raw)
      local paragraph=block.format=="paragraph"
      if paragraph then
        if raw.measured_width~=prose_width then
          raw.measured_width=prose_width
          raw.measured_source=paragraph_source(raw.source,prose_width)
        end
        block.source=raw.measured_source
      end
      block.key = tostring(block.first)..":"..tostring(block.start_col or 0)
      local is_editing = editing(raw)
      local desired = block.format and 1 or block.kind == "image" and (block.direct and 1 or math.ceil(options.image_rows * (vim.b[buf].lumen_image_zoom or 1)))
        or (block.inline and math.max(1,options.inline_rows) or options.math_rows)
      if block.error then problem(block,block.error)
      elseif block.kind == "image" and image_count < 8
        and (block.path or (block.tikz and not is_editing and vim.b[buf].lumen_tikz_preview)) then
        image_count = image_count+1
        local result,load_error
        local path,err=block.path
        -- Markdown references share a resolved local path within a buffer
        -- revision. TeX may change graphicspath between two occurrences.
        local path_key=block.tex_paths and block.key or block.path
        if state.scrolling and path_key and cached.image_paths[path_key] then
          result=media.revisit(cached.image_paths[path_key],block.page)
        end
        -- Pictures determine many virtual rows. Keep the resident decoder
        -- independent of math pacing to avoid late image-height changes.
        -- Never start a TeX toolchain for a transient scroll position.
        local defer=rune_vectors and state.scrolling and block.tikz
        if not result and not defer then
          if not block.direct and not directory then
            directory = vim.fs.dirname(name) or vim.fn.getcwd()
            root = (state.scrolling and cached.project_root) or project.root(directory)
            cached.project_root=root
          end
          if block.tikz then
            path,err=tikz.preview(block.tikz,block.libraries,root,M.refresh)
          elseif not block.direct then
            if block.tex_paths then path,err=tex.image_path(block,directory,resolve_local)
            else path,err=resolve_local(path,directory) end
            cached.image_paths[path_key]=path
          end
          if path then result,load_error = media.load(path,nil,block.page,nil,state.scrolling and not block.direct) end
        end
        if err or (not block.direct and load_error and load_error~='Loading preview...') then problem(block,err or load_error) end
        if block.direct and not result then result=media.display(buf) end
        block.asset = (block.direct or not is_editing) and result and result.id or nil
        if block.asset then
          selected=selected+1
          if block.path then reader_images[block.path]=block.asset end
        end
      elseif block.kind == "math" then
        local compact = block.inline == true and not M.expanded_math(block.source)
        local ink=block.ink or foreground
        local result = math_renderer.get(block.source, ink, compact,block.format)
        if result and result.error and not result.quota then
          if not paragraph then problem(block,result.error) end
        elseif selected >= limit then problem(block,"Visible preview limit (256). Scroll or narrow the visible region.")
        else
        selected=selected+1
        requests[#requests+1] = {source=block.source,foreground=ink,compact=compact,format=block.format}
        -- Don't queue each inline formula a second time while its paragraph
        -- is in flight. On a miss during fast scrolling, allow cached inline
        -- assets through. Failure, oversize or editing retains the fallback.
        if (paragraph or raw.tex_prose) and (not state.scrolling or state.refill) and (not result or result.pending) then
          composed[block.first]=true
        end
        if result and result.quota and result.error then problem(block,result.error) end
        if result and result.id and not is_editing then
          block.asset = result.id
          block.raster_scale = (block.format=="table" or paragraph) and 1 or math_renderer.scale
          local columns
          desired,columns,block.above = math_renderer.measure(result,block.inline,desired,block.raster_scale)
          if raw.tex_prose and block.format=="heading" then composed[block.first]=true end
          if paragraph then
            desired=math.max(1,math.ceil(result.height/20))
            -- Retain all source and inline anchors if the block cannot fit.
            if desired>40 or result.width>prose_width*9 then block.asset=nil;desired=1
            else composed[block.first]=true end
          end
          block.baseline = block.inline and result.baseline or nil
          block.baseline_offset = block.inline and math_renderer.baseline_offset(result,block.raster_scale) or 0
          if desired+(block.above or 0) > 40 then
            block.asset = nil; problem(block,"Formula exceeds the 40-row preview limit at the readable font size.")
          end
          if block.inline then
            block.columns = columns
            if block.columns <= available and result.anchor then block.anchor = placement_anchor(buf,block.key)
            else block.asset = nil; problem(block,"Window too narrow for this formula at the readable size; widen it or use a display equation.") end
          end
        end
        end
      end
      if block.asset then
        block.extra = math.max(0, desired-(block.last-block.first+1))
        if block.tex_prose and block.extra>0 then
          -- Wrapped source already consumes physical rows. Only add the
          -- deficit. Shared extmarks must also fit the least-wrapped split.
          local own=desired
          for _,range in ipairs(ranges) do
            if not range[4] then own=1;break end
            local row=block.first-1
            local lines=vim.api.nvim_win_text_height(range[4],{start_row=row,end_row=row,start_vcol=0})
            own=math.min(own,math.max(1,lines.all))
          end
          block.extra=desired-own
        end
        if block.anchor then
          inline_marks[block.key]=block
          slot_rows[block.first]=true
        else
          extra_rows[block.last] = math.max(extra_rows[block.last] or 0, block.extra)
          above_rows[block.first] = math.max(above_rows[block.first] or 0,block.above or 0)
        end
        usable[#usable+1] = block
        signature[#signature+1] = table.concat({block.first,block.start_col or 0,block.asset,block.anchor or 0,block.columns or 0,block.extra,block.above or 0},":")
      end
    end
  end
  local error_signature=vim.json.encode(diagnostics)
  if cached.error_signature~=error_signature then
    vim.diagnostic.set(error_ns,buf,diagnostics)
    cached.error_signature=error_signature
  end
  local current = table.concat(signature,"|") .. ":" .. vim.o.columns
  if cached.signature ~= current then
    -- Preserve marks on unchanged lines while the viewport moves. When
    -- edits moved an anchor the invalidated signature forces a fresh set.
    local old=cached.signature and cached.inline_marks
    if not old then vim.api.nvim_buf_clear_namespace(buf,ns,0,-1);old={} end
    local marks={}
    for key,block in pairs(inline_marks) do
      local prev=old[key]
      if prev and (block.kind~="fence" or prev.fence_end==block.last)
          and prev.anchor==block.anchor and prev.label==block.label and prev.style==block.style
          and prev.body_start==block.body_start and prev.body_end==block.body_end
          and prev.columns==block.columns and prev.last==block.end_col then
        marks[key]=prev
        old[key]=nil
      elseif block.kind=="fence" then
        marks[key]=focus.fence(buf,ns,block)
      elseif block.kind=="style" then
        marks[key]=styles.mark(buf,ns,block)
      else
        local text=block.label or math_renderer.text(block.anchor,block.columns)
        local id=vim.api.nvim_buf_set_extmark(buf, ns, block.first-1, block.start_col-1, {
          end_col=block.end_col, conceal="", virt_text={{text,block.label and "Special" or "LumenSlot"}},
          virt_text_pos="inline", priority=4096, right_gravity=false,
        })
        marks[key]={id=id,anchor=block.anchor,columns=block.columns,label=block.label,last=block.end_col}
      end
    end
    for _,mark in pairs(old) do
      for _,id in ipairs(mark.ids or {mark.id}) do vim.api.nvim_buf_del_extmark(buf,ns,id) end
    end
    cached.inline_marks=marks
    sync_rows(buf,cached,ranges,extra_rows,above_rows)
    cached.signature = current
    cached.positions = mark_positions(buf)
    -- Extmark edits invalidate their affected lines in Neovim. update() flushes
    -- those pending changes before measuring the screen. Do not force a
    -- buffer-wide redraw (especially while a completion popup is updating).
  end
  -- Only neighbours of a live formula can change its horizontal position.
  -- Opening an unrelated link should leave the window's padding untouched.
  local neighbours={}
  for _,ref in ipairs(references) do
    if slot_rows[ref.row] then neighbours[#neighbours+1]=ref.key end
  end
  if markers then
    for row in pairs(slot_rows) do
      if row-1>=markers[1] and row-1<=markers[3] then
        neighbours[#neighbours+1]=table.concat(markers,":")
        break
      end
    end
  end
  cached.references=table.concat(neighbours,"|")
  cached.reader_images=reader_images
  return usable, selected
end

-- Observe only active preview ranges, not every line in the file. Some layout
-- changes (folds, option changes, plugin float movement) have no CursorMoved or
-- WinScrolled event. Reading the settled screen does not redraw or re-typeset it.
local function geometry_signature()
  local result={}
  for _,view in ipairs(window_layout.collect()) do
    local win=view.win
    local saved=vim.api.nvim_win_call(win,vim.fn.winsaveview)
    local positions={}
    for _,probe in ipairs(state.probes[win] or {}) do
      positions[#positions+1]={vim.fn.screenpos(win,probe[1],probe[2]),
        vim.fn.screenpos(win,probe[3],probe[4]),
        vim.api.nvim_win_call(win,function()return vim.fn.foldclosed(probe[1]) end)}
    end
    result[#result+1]={win,view.buf,view.text,view.clips,view.info.topline,view.info.botline,
      saved.leftcol,saved.skipcol,saved.topfill,vim.wo[win].wrap,vim.wo[win].linebreak,
      vim.wo[win].breakindent,vim.wo[win].conceallevel,positions}
  end
  return vim.json.encode(result)
end

function M.observe()
  if not state.enabled or state.pending or state.scrolling then return end
  if geometry_signature()~=state.observed then M.refresh() end
end

local function update()
  if not state.enabled then return end
  slot_clock=slot_clock+1
  -- Preview is per environment, not a global Normal-mode/float switch.
  -- The actual Neovim stacking order clips only areas occupied by popups.
  local wins, layouts = {}, {}
  for _,view in ipairs(window_layout.collect()) do
    -- Layout belongs to editor viewports, not their currently unoccluded
    -- pixels. A menu must not remove a view from width/range calculations.
    if view.viewport then wins[#wins+1]=view.win;layouts[view.win]=view end
  end
  local prepared = {}
  local visible_buffers = {}
  local normal = vim.api.nvim_get_hl(0, {name="Normal",link=false})
  local foreground = normal.fg and string.format("#%06x",normal.fg) or "#d6dedc"
  local background = normal.bg or 0x14181b
  local slot_hl = vim.api.nvim_get_hl(0,{name="LumenSlot",link=false})
  if slot_hl.fg ~= background or slot_hl.bg ~= background then vim.api.nvim_set_hl(0,"LumenSlot",{fg=background,bg=background}) end
  local ranges = {}
  for _, win in ipairs(wins) do
    local buf = vim.api.nvim_win_get_buf(win)
    local info = layouts[win].info
    ranges[buf] = ranges[buf] or {}
    -- A preceding image can still occupy the viewport through virtual topfill.
    ranges[buf][#ranges[buf]+1] = {info.topline,info.botline,layouts[win].text.width,vim.wo[win].wrap and win}
  end
  local prepared_buffers, remaining, math_requests, nearby = {}, MAX_ITEMS, {}, {}
  for _, win in ipairs(wins) do
    local buf = vim.api.nvim_win_get_buf(win)
    if vim.bo[buf].buftype == "" or media.viewer(buf) then
      local blocks = prepared_buffers[buf]
      if not blocks then
        local selected
        blocks, selected = blocks_for(buf,ranges[buf],foreground,remaining,math_requests,nearby)
        prepared_buffers[buf] = blocks; remaining = remaining-selected
      end
      local cached=state.buffers[buf]
      local has_inline=cached and cached.inline_marks and next(cached.inline_marks)
      if has_inline or (cached and (cached.editing_inline or (focus and focus.markdown(buf)))) then
        if not state.windows[win] then state.windows[win] = {level=vim.wo[win].conceallevel,cursor=vim.wo[win].concealcursor} end
        local level = math.max(2,state.windows[win].level)
        if vim.wo[win].conceallevel ~= level then vim.wo[win].conceallevel = level end
        if vim.wo[win].concealcursor ~= "nvic" then vim.wo[win].concealcursor = "nvic" end
      elseif state.windows[win] then
        vim.wo[win].conceallevel = state.windows[win].level
        vim.wo[win].concealcursor = state.windows[win].cursor
        state.windows[win] = nil
      end
      visible_buffers[buf] = true; prepared[win] = { buf = buf, blocks = blocks }
    end
  end
  -- One combined request set pins every visible buffer's assets during eviction.
  math_renderer.prepare(math_requests, M.refresh, nearby, state.scrolling, rune_vectors and not state.refill)
  for buf in pairs(state.buffers) do if not visible_buffers[buf] then
    if focus then focus.clear(buf) end
    if vim.api.nvim_buf_is_valid(buf) then
      vim.api.nvim_buf_clear_namespace(buf, ns, 0, -1); vim.api.nvim_buf_clear_namespace(buf,row_ns,0,-1)
      vim.diagnostic.reset(error_ns,buf)
    end
    state.buffers[buf] = nil
  end end
  for win, saved in pairs(state.windows) do if not prepared[win] then
    if vim.api.nvim_win_is_valid(win) then
      vim.wo[win].conceallevel=saved.level; vim.wo[win].concealcursor=saved.cursor
    end
    state.windows[win]=nil
  end end
  lineheight.retain(prepared)
  for win,info in pairs(prepared) do
    local cached=state.buffers[info.buf]
    lineheight.apply(win,info.buf,info.blocks,layouts[win].text.width,cached and cached.references)
  end
  vim.cmd("redraw")
  -- Extmarks/above-rows can scroll a view during redraw. Never combine current
  -- screenpos() values with a pre-redraw viewport/clip snapshot.
  for _,view in ipairs(window_layout.collect()) do layouts[view.win]=view end
  local items, budget = {}, 0
  local anchors = {}
  state.probes={}
  for _, win in ipairs(wins) do
    local info = prepared[win]
    if info then
      local view = layouts[win]
      local origin = view.origin
      local bottom = view.text.row + view.text.height
      local win_info = view.info
      local width = view.text.width
      state.probes[win]={}
      for _, block in ipairs(info.blocks) do
        state.probes[win][#state.probes[win]+1]={block.first,block.start_col or 1,block.last,block.end_col or 1}
        local folded
        if win==vim.api.nvim_get_current_win() then folded=vim.fn.foldclosed(block.first)~=-1
        else folded=vim.api.nvim_win_call(win,function()return vim.fn.foldclosed(block.first)~=-1 end) end
        if not folded then
        if block.anchor then
          if not anchors[block.anchor] and #items < MAX_ITEMS then
            local item={id="slot:"..block.anchor,kind="math",anchor=block.anchor,
              object=object_info(info.buf,block),
              row=0,col=0,width=block.columns,height=1+block.extra,inline=true,source=block.asset,
              raster_scale=block.raster_scale,baseline=block.baseline,baseline_offset=block.baseline_offset,above=block.above or 0,clips={}}
            anchors[block.anchor] = item;items[#items+1] = item
          end
          local item=anchors[block.anchor]
          if item then for _,clip in ipairs(view.clips) do if #item.clips<128 then item.clips[#item.clips+1]=clip end end end
        else
        local first = vim.fn.screenpos(win, block.first, block.start_col or 1)
        local last_line = vim.api.nvim_buf_get_lines(info.buf, block.last - 1, block.last, false)[1] or ""
        -- With 'nowrap', screenpos() reports row zero for source bytes
        -- past the right edge. A measured paragraph already wraps to the
        -- viewport and has reserved its own rows, so only its start matters.
        local single_line = block.first==block.last and
          (block.format=="paragraph" or block.format=="heading") and not vim.wo[win].wrap
        local last = single_line and first or vim.fn.screenpos(win, block.last, block.end_col or math.max(1, #last_line))
        local height = last.row - first.row + 1 + block.extra
        local col = origin[2] - 1 + win_info.textoff
        local item_width = width
        local visible = true
        local content_rows, clip_top, viewer = height, 0, media.viewer(info.buf)
        if block.kind == "image" then
          local anchored = first.row ~= 0
          if viewer then
            first.row = origin[1] + 2; last.row = first.row
            content_rows = math.max(1, bottom - first.row + 1)
            anchored = true
          elseif block.tikz and anchored and last.row == 0 then
            -- Measure an offscreen closing line without extending the image
            -- beyond the remaining visible rows.
            local rows = vim.api.nvim_win_text_height(win, {
              start_row = block.first - 1, start_vcol = 0, end_row = block.last - 1,
            })
            content_rows = math.min(300, rows.all + block.extra, bottom - first.row + 1)
          elseif first.row == 0 then
            local view = vim.api.nvim_win_call(win, vim.fn.winsaveview)
            if view.topline == block.last + 1 and (view.topfill or 0) > 0 then
              first.row = origin[1] - (content_rows - view.topfill); last.row = first.row
              anchored = true
            end
          end
          clip_top = math.max(0, origin[1] - first.row)
          height = math.min(content_rows - clip_top, bottom - math.max(first.row, origin[1]) + 1)
          if anchored and height > 0 then first.row = math.max(first.row, origin[1]); last.row = first.row
          else visible = false end
        end
        if block.inline then
          item_width = last.endcol - first.col + 1
          col = first.col - 1
          -- Never cover neighboring prose, wrapped source, folds, or a concealed span.
          local source_text = last_line:sub(block.start_col, block.end_col)
          visible = first.row == last.row and item_width == vim.fn.strdisplaywidth(source_text)
            and col >= origin[2] - 1 + win_info.textoff and col + item_width <= origin[2] - 1 + win_info.textoff + width
          -- Virtual rows follow the WHOLE buffer line, not just the formula span.
          -- A wrapped prose tail must never be covered by an expanded formula.
          if block.extra > 0 then visible = visible and vim.fn.screenpos(win, block.last, math.max(1, #last_line)).row == first.row end
          local cursor = vim.api.nvim_win_get_cursor(win)
          if win == vim.api.nvim_get_current_win() and cursor[1] == block.first
            and cursor[2] + 1 >= block.start_col and cursor[2] + 1 <= block.end_col then visible = false end
        end
        local exposed=false
        for _,clip in ipairs(view.clips) do
          if window_layout.intersect({row=first.row-1,col=col,width=item_width,height=height},clip) then exposed=true;break end
        end
        if exposed and first.row > 0 and last.row > 0 and first.row >= origin[1] and first.row - 1 + height <= bottom
          and visible and height > 0 and height <= 300 and item_width > 0 and #items < MAX_ITEMS then
          local cost = #(block.source or "")
          if block.kind == "image" or budget + cost <= 100000 then
            if block.kind == "math" then budget = budget + cost end
            items[#items + 1] = { id = win .. ":" .. info.buf .. ":" .. block.first, kind = block.kind,
              object = object_info(info.buf,block),
              row = first.row - 1, col = col, width = item_width, height = height,
              source = block.asset, inline = block.inline or false, clips = view.clips,
              raster_scale = block.raster_scale,
              align_left = block.format=='heading' or block.format=='table' or block.format=='paragraph',
              content_rows = block.kind == "image" and content_rows or 0, clip_top = clip_top,
              viewer = viewer ~= nil, zoom = viewer and viewer.zoom or 1,
              pan_x = viewer and viewer.x or 0, pan_y = viewer and viewer.y or 0, paused = viewer and viewer.paused or false }
          end
        end
        end
        end
      end
    end
  end
  emit(items, false)
  if not state.scrolling then state.observed=geometry_signature() end
end

-- Reposition hits at normal frame cadence. A long continuous wheel gesture
-- must also progress on unseen pages, but not queue every passing viewport.
local refill_interval=80
local function resume_previews()
  if not state.enabled or not state.scrolling then return end
  local remaining=50-(vim.uv.now()-state.scrolling)
  if remaining>0 then vim.defer_fn(resume_previews,remaining); return end
  state.scrolling=nil; state.next_refill=nil
  M.refresh()
end
function M.refresh(event)
  if state.enabled and type(event)=="table" and event.event=="WinScrolled" then
    local now=vim.uv.now()
    if state.scrolling or (state.previous_scroll and now-state.previous_scroll<50) then
      if not state.scrolling then
        vim.defer_fn(resume_previews,50)
        state.next_refill=now+refill_interval
      end
      state.scrolling=now
    end
    state.previous_scroll=now
  end
  if not state.enabled or state.pending then return end
  state.pending = true
  vim.defer_fn(function()
    state.pending = false
    state.refill=rune_vectors and state.scrolling and vim.uv.now()>=state.next_refill
    if state.refill then state.next_refill=vim.uv.now()+refill_interval end
    media.begin_view()
    local ok, err = pcall(update)
    media.finish_view(ok)
    if not ok then
      clear_marks(); restore_windows(); emit({}, true)
      -- The idle observer may retry after a failed layout. Report the fault
      -- once until it changes or an update succeeds; keep recovery enabled.
      local message=tostring(err)
      if state.last_error~=message then
        state.last_error=message
        vim.schedule(function() vim.notify("Lumen: " .. message, vim.log.levels.WARN) end)
      end
    else
      state.last_error=nil
    end
  end, options.debounce)
end

function M.disable()
  state.enabled = false
  state.scrolling=nil;state.previous_scroll=nil
  math_renderer.prepare({}, nil)
  media.begin_view()
  media.finish_view(true)
  restore_windows()
  clear_marks()
  state.buffers = {}; state.probes={}; state.observed=nil; emit({}, true)
end

-- Schedule only the first visible math batch before the plugin manager's
-- post-startup work. Geometry and buffer marks still use the normal pass.
local function prime_first_view()
  if not math_renderer.warm() then return end
  local buf=vim.api.nvim_get_current_buf()
  local ft=vim.bo[buf].filetype
  if ft~="markdown" and ft~="tex" and ft~="plaintex" then return end
  local n=math.min(vim.api.nvim_buf_line_count(buf),vim.api.nvim_win_get_height(0),80)
  if vim.fn.line("w0")~=1 or vim.api.nvim_buf_get_offset(buf,n)>65536 then return end
  local normal=vim.api.nvim_get_hl(0,{name="Normal",link=false})
  local foreground=normal.fg and string.format("#%06x",normal.fg) or "#d6dedc"
  local requests={}
  local lines=vim.api.nvim_buf_get_lines(buf,0,n,false)
  local blocks=M.preview_blocks(lines,ft,buf)
  local info=vim.fn.getwininfo(vim.api.nvim_get_current_win())[1]
  local width=info and math.min(450,info.width-info.textoff) or 0
  local cursor=vim.api.nvim_win_get_cursor(0)
  local mode=vim.api.nvim_get_mode().mode
  local composed
  for _,b in ipairs(blocks) do
    local paragraph=b.format=="paragraph"
    local on_source=(paragraph or b.tex_prose) and cursor[1]==b.first and not reading_start(b,cursor,mode)
    if b.kind=="math" and b.source and not b.error and not on_source
        and (not paragraph or width>=16)
        and not (b.inline and composed==b.first) and (rune_vectors or not b.format) then
      if paragraph or b.tex_prose then composed=b.first end
      requests[#requests+1]={source=paragraph and paragraph_source(b.source,width) or b.source,
        format=b.format,foreground=b.ink or foreground,compact=b.inline==true and not M.expanded_math(b.source)}
      if #requests==24 then break end
    end
  end
  if #requests>0 then math_renderer.prepare(requests,M.refresh,{}) end
end

function M.setup(opts)
  options = vim.tbl_extend("force", options, opts or {})
  for _, key in ipairs({ "math_rows", "image_rows" }) do options[key] = math.max(1, math.min(40, math.floor(tonumber(options[key]) or 5))) end
  options.inline_rows = math.max(0, math.min(8, math.floor(tonumber(options.inline_rows) or 0)))
  options.debounce = math.max(16, math.min(1000, tonumber(options.debounce) or 16))
  if vim.env.TERM_PROGRAM ~= "LumenIced" then return M end
  if rune_vectors then math_renderer.sync_font() end
  M.configure_syntax()
  dofile(vim.fs.joinpath(vim.fs.dirname(debug.getinfo(1,'S').source:sub(2)),'display.lua')).setup()
  state.enabled = true
  -- Virtual diagnostics do not edit the buffer or open disruptive floating popups.
  vim.diagnostic.config({signs=false,underline=false,update_in_insert=false,
    virtual_text={prefix="!",source=false,format=function(d)
      return "预览失败 · "..vim.fn.strcharpart(d.message,0,70).." [:LumenErrors]"
    end}},error_ns)
  media.setup()
  dofile(vim.fs.joinpath(vim.fs.dirname(debug.getinfo(1,"S").source:sub(2)),"reader.lua"))(
    media,function() return state.buffers end)
  local group = vim.api.nvim_create_augroup("LumenRichPreview", { clear = true })
  if styles then vim.api.nvim_create_autocmd("ColorScheme",{group=group,callback=styles.recolor}) end
  vim.api.nvim_create_autocmd({ "BufWinEnter", "BufFilePost", "BufWritePost", "TextChanged", "TextChangedI", "TextChangedP", "CursorMoved", "CursorMovedI", "WinScrolled", "VimResized", "WinResized", "ModeChanged", "WinEnter", "WinNew", "WinClosed", "ColorScheme", "CompleteChanged", "CompleteDone" }, { group = group, callback = M.refresh })
  vim.api.nvim_create_autocmd("SafeState",{group=group,callback=M.observe})
  -- which-key opens with eventignore=all and waits inside getchar(), where
  -- SafeState is not emitted. Observe geometry while it waits as well. This
  -- compares only visible preview probes; an unchanged layout emits nothing.
  if state.observer then state.observer:stop();state.observer:close() end
  state.observer=vim.uv.new_timer()
  state.observer:start(100,100,vim.schedule_wrap(function()
    if state.enabled and not state.scrolling then
      if math_renderer.sync_font() then clear_marks();state.buffers={};M.refresh() end
      M.observe()
    end
  end))
  vim.api.nvim_create_autocmd("OptionSet",{group=group,
    pattern={"wrap","linebreak","breakindent","showbreak","number","relativenumber",
      "numberwidth","signcolumn","foldcolumn","foldenable","foldlevel","foldmethod",
      "conceallevel","concealcursor","winbar","scrolloff","sidescrolloff"},callback=M.refresh})
  vim.api.nvim_create_autocmd("User",{group=group,
    pattern={"BlinkCmpMenuOpen","BlinkCmpMenuClose","BlinkCmpMenuPositionUpdate"},callback=M.refresh})
  vim.api.nvim_create_autocmd("VimLeavePre", { group = group, callback = function()
    -- Pending CursorMoved/WinScrolled timers must not launch another helper after cleanup.
    state.enabled = false
    if state.observer then state.observer:stop();state.observer:close();state.observer=nil end
    math_renderer.reset(); tikz.reset(); emit({}, true)
  end })
  vim.api.nvim_create_autocmd("BufWipeout", { group = group, callback = function(args)
    if focus then focus.clear(args.buf) end
    state.buffers[args.buf] = nil
    if tex_prose then tex_prose.forget(args.buf) end
  end })
  if tex_prose then
    vim.api.nvim_create_autocmd({"BufReadPost","BufWritePost","FocusGained"}, {group=group,callback=function(args)
      local buf=args.buf
      if tex_prose.forget(buf) and state.buffers[buf] then
        state.buffers[buf].tick=nil
        M.refresh()
      end
    end})
  end
  vim.api.nvim_create_user_command("LumenImage", function(args)
    if not media.supported(args.args) then vim.notify("Lumen: choose PNG, JPEG, WebP, GIF or PDF", vim.log.levels.WARN); return end
    vim.cmd("edit " .. vim.fn.fnameescape(args.args))
  end, { nargs = 1, complete = "file", force = true })
  vim.api.nvim_create_user_command("LumenTikzEnable", function()
    vim.b.lumen_tikz_preview = true
    M.refresh()
  end, { force = true })
  vim.api.nvim_create_user_command("LumenTikzDisable", function()
    vim.b.lumen_tikz_preview = false
    M.refresh()
  end, { force = true })
  vim.api.nvim_create_user_command("LumenTikzPreamble", function(args)
    local dir = vim.fs.dirname(vim.api.nvim_buf_get_name(0)) or vim.fn.getcwd()
    local root = project.root(dir)
    local name = args.bang and "" or (args.args ~= "" and args.args or nil)
    local path, err = tikz.preamble(root, name)
    if not path then
      vim.notify(err, vim.log.levels.WARN)
      return
    end
    vim.notify(path ~= "" and ("TikZ 导言片段 " .. path) or "当前工程使用默认 TikZ 导言区")
    M.refresh()
  end, { nargs = "?", bang = true, force = true })
  vim.api.nvim_create_user_command("LumenInlineRows", function(args)
    local rows = tonumber(args.args)
    if not rows or rows < 0 or rows > 8 or rows % 1 ~= 0 then vim.notify("Lumen: minimum inline rows must be 0..8 (0 = automatic)", vim.log.levels.WARN); return end
    options.inline_rows = rows; clear_marks(); state.buffers = {}; M.refresh()
  end, { nargs = 1, force = true })
  vim.api.nvim_create_user_command("LumenProse", function()
    if not rune_vectors then
      vim.notify("LumenProse requires Rune vector previews (lumen-preview and lumen-media)", vim.log.levels.WARN)
      return
    end
    local buf=vim.api.nvim_get_current_buf()
    vim.b[buf].lumen_prose=not prose_enabled(buf)
    if state.buffers[buf] then state.buffers[buf].tick=nil end
    M.refresh()
  end, { force = true })
  vim.api.nvim_create_user_command("LumenToggle", function() if state.enabled then M.disable() else state.enabled = true; M.refresh() end end, { force = true })
  vim.api.nvim_create_user_command("LumenCache", function(args)
    if args.args ~= "" then
      local n = args.args:match("^%d+$") and tonumber(args.args)
      if not n or n < 16 or n > 2048 then
        vim.notify("用法  :LumenCache 16–2048（MiB）", vim.log.levels.WARN)
        return
      end
      vim.env.LUMEN_PREVIEW_CACHE_MIB = tostring(n)
      vim.cmd.LumenRefresh()
    end
    local bytes, count = math_renderer.stats()
    vim.notify(("Lumen 预览上限 %d MiB · 公式与排版缓存 %.1f MiB（%d 项）"):format(
      math_renderer.limit(), bytes/1048576, count))
  end, { nargs = "?", force = true })
  vim.api.nvim_create_user_command("LumenRefresh", function()
    if tex_prose then for buf in pairs(state.buffers) do tex_prose.forget(buf) end end
    media.reset()
    tikz.reset()
    math_renderer.reset()
    clear_marks()
    state.buffers = {}; M.refresh()
  end, { force = true })
  vim.api.nvim_create_user_command("LumenErrors",function()
    local items={}
    for _,d in ipairs(vim.diagnostic.get(nil,{namespace=error_ns})) do
      items[#items+1]={bufnr=d.bufnr,lnum=d.lnum+1,col=d.col+1,text=d.message,type="W"}
    end
    if #items==0 then vim.notify("Lumen: 当前可见区域没有预览错误"); return end
    vim.fn.setloclist(0,{}," ",{title="Lumen preview errors",items=items})
    vim.cmd.lopen()
  end,{force=true})
  prime_first_view()
  M.refresh()
  return M
end

return M
