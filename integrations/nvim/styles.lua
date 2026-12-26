-- Inline text stays on Neovim's grid. Only the opening and closing bytes
-- are concealed, so editing a neighbour never replaces or reflows the prose.
local M = {}
local api=vim.api
local names={textbf="bold",textit="italic",emph="italic",underline="underline",
  sout="strikethrough",texttt="code"}
local tags={b="bold",strong="bold",i="italic",em="italic",s="strikethrough",
  del="strikethrough",u="underline",code="code"}
local palette
local function color(model,s)
  s=vim.trim(s):lower()
  if model=="" then
    if not palette then
      local dir=vim.fs.dirname(debug.getinfo(1,"S").source:sub(2))
      local file=vim.fs.joinpath(dir,"tex-colors.json")
      if not vim.uv.fs_stat(file) then file=vim.fs.joinpath(dir,"../../assets/tex-colors.json") end
      palette=vim.json.decode(table.concat(vim.fn.readfile(file)))
    end
    if palette[s] then return "#"..palette[s] end
  end
  if model=="" or model:lower()=="html" then
    local hex=s:match("^#?(%x+)$")
    if hex and #hex==6 then return "#"..hex end
    if hex and #hex==3 then return "#"..hex:gsub(".", "%0%0") end
  elseif model=="RGB" or model=="rgb" then
    local channels=vim.split(s,",",{plain=true})
    if #channels~=3 then return end
    local rgb="#"
    for _,v in ipairs(channels) do
      v=vim.trim(v)
      local n=tonumber(v)
      if not n or n<0 then return end
      if model=="RGB" then
        if n>255 or not v:match("^%d+$") then return end
      elseif n<=1 and v:match("^[%d.]+$") then n=math.floor(n*255+0.5)
      else return end
      rgb=rgb..string.format("%02x",n)
    end
    return rgb
  end
end

local function html_style(tag,args)
  if tags[tag] and vim.trim(args)=="" then return tags[tag] end
  local value
  if tag=="font" then
    value=args:match([[^%s+color%s*=%s*["']?([^%s"']+)["']?%s*$]])
  elseif tag=="span" then
    local css=args:match([[^%s+style%s*=%s*"([^"]+)"%s*$]]) or args:match([[^%s+style%s*=%s*'([^']+)'%s*$]])
    value=css and css:match("^%s*color%s*:%s*([^;]+)%s*;?%s*$")
  end
  if not value then return end
  value=vim.trim(value)
  local rgb=value:match("^rgb%s*%(([^()]*)%)$")
  return color(rgb and "RGB" or "",rgb or value)
end

-- Preserve byte offsets when excluding existing math, inline code, escaped
-- commands and URLs. The original string is never passed to an evaluator.
local function mask(s)
  return string.rep("\1",#s)
end
local function protect(line,blocks,first,md)
  local parts,at={},1
  for j=first,#blocks do
    local b=blocks[j]
    if not b.inline then return end -- composed heading
    parts[#parts+1]=line:sub(at,b.start_col-1)
    parts[#parts+1]=string.rep("\1",b.end_col-b.start_col+1)
    at=b.end_col+1
  end
  parts[#parts+1]=line:sub(at)
  local s=table.concat(parts):gsub("\\[\\{}<>`]",mask)
  if md then
    s=s:gsub("%]%b()",mask)
    local i=1
    while true do
      local a,b=s:find("`+",i)
      if not a then break end
      local _,z=s:find(s:sub(a,b),b+1,true)
      s=s:sub(1,a-1)..string.rep("\1",(z or #s)-a+1)..s:sub((z or #s)+1)
      i=(z or #s)+1
    end
  end
  return s
end

function M.scan(line,row,blocks,first,md)
  if #line>4096 or not line:find(md and "[\\<]" or "\\") then return end
  local s=protect(line,blocks,first,md)
  if not s then return end
  local last_inline=#blocks
  local function add(from,to,a,b,style)
    if not style or a>b or to>#s then return end
    -- A formula inside a color group is still its own editable element.
    -- Pass the nearest group's validated color through the normal cache key.
    if style:sub(1,1)=="#" then
      for j=first,last_inline do
        local inner=blocks[j]
        if inner.kind=="math" and inner.start_col>=a and inner.end_col<=b and
            (not inner.color_start or a>inner.color_start) then
          inner.ink,inner.color_start=style,a
        end
      end
    end
    blocks[#blocks+1]={first=row,last=row,kind="style",inline=true,start_col=from,end_col=to,
      body_start=a,body_end=b,style=style}
  end
  for start,cmd,pos in s:gmatch("()\\(%a+)%s*()") do
    local style=names[cmd]
    if cmd=="color" or cmd=="textcolor" then
      local model=s:match("^%b[]",pos)
      if model then pos=s:find("%S",pos+#model) or #s+1 end
      local spec,tail=s:match("^%{([^{}]+)%}%s*()",pos)
      if spec then
        style=color(model and vim.trim(model:sub(2,-2)) or "",spec)
        pos=tail
      end
    end
    if style then
      local from=cmd=="color" and s:sub(1,start-1):match("()%{%s*$")
      if from then
        local _,to=s:find("^%b{}",from)
        if to then add(from,to,pos,to-1,style) end
      else
        local _,to=s:find("^%b{}",pos)
        if to then add(start,to,pos+1,to-1,style)
        elseif cmd=="color" and s:sub(pos,pos)~="{" then
          -- An ungrouped switch is confined to its line or next switch.
          local stop=s:find("\\color%f[^%a]",pos) or #s+1
          local close=s:find("}",pos,true)
          to=math.min(stop-1,(close or #s+1)-1)
          if not s:sub(pos,to):find("{",1,true) then add(start,to,pos,to,style) end
        end
      end
    end
  end
  if not md then return end
  local stack={}
  for start,slash,tag,args,tail in s:gmatch("()<(/?)(%a+)([^<>]*)>()") do
    tag=tag:lower()
    if tags[tag] or tag=="font" or tag=="span" then
      if slash=="" then
        stack[#stack+1]={tag=tag,start=start,body=tail,style=html_style(tag,args:lower())}
      else
        local open=table.remove(stack)
        if open and open.tag==tag and args=="" then add(open.start,tail-1,open.body,start-1,open.style) end
      end
    end
  end
end

local groups={}
local function highlight(style)
  if groups[style] then return groups[style] end
  local key="LumenInline"..style:gsub("#","Color")
  local hl=style:sub(1,1)=="#" and {fg=style} or style=="code" and {link="String"} or {[style]=true}
  api.nvim_set_hl(0,key,hl)
  groups[style]=key
  return key
end

function M.recolor()
  local old=groups
  groups={}
  for style in pairs(old) do highlight(style) end
end

function M.mark(buf,ns,b)
  local ids={}
  local function range(a,z,opts)
    if z<a then return end
    opts.end_col=z
    opts.right_gravity=false
    ids[#ids+1]=api.nvim_buf_set_extmark(buf,ns,b.first-1,a-1,opts)
  end
  range(b.start_col,b.body_start-1,{conceal="",priority=4096})
  -- Later (inner) openers win when color groups are nested.
  range(b.body_start,b.body_end,{hl_group=highlight(b.style),hl_mode="combine",priority=200+math.floor(b.start_col/2)})
  range(b.body_end+1,b.end_col,{conceal="",priority=4096})
  return {ids=ids,style=b.style,body_start=b.body_start,body_end=b.body_end,last=b.end_col}
end
return M
