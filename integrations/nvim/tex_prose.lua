-- Convert a single LaTeX source line into a preview. Buffer bytes, cursor
-- offsets and inline math ranges always refer to the original TeX.
local M = {}
local headings = {chapter=1, section=1, subsection=2, subsubsection=3, paragraph=4, subparagraph=5}
local styles = {textbf=true, textit=true, textnormal=true, textrm=true, textsf=true, emph=true, mbox=true}
local refs = {ref=true, eqref=true, pageref=true, cite=true, citep=true}
local escapes = {['%']='%', ['&']='&', ['#']='#', ['_']='_', ['$']='\\$',
  ['{']='{', ['}']='}', [' ']=' ', [',']=' ', [';']=' ', [':']=' '}
local function safe_number(s)
  -- Never feed commands, markup or arbitrary auxiliary data to the renderer.
  if s and #s<=48 and s:match('^[%w.:%-]+$') then return s end
end

-- Only a regular sibling file is eligible. Do not follow \@input, include
-- paths, links, or run TeX. Unresolved keys remain identifiable as keys.
local function read_aux(path)
  local t={ref={},pageref={},cite={}}
  local st=vim.uv.fs_lstat(path)
  if not st or st.type~='file' or st.size>2*1024*1024 then return t end
  local f=io.open(path,'rb')
  if not f then return t end
  local data=f:read(st.size)
  f:close()
  for line in (data or ''):gmatch('[^\r\n]+') do
    local key,num,page=line:match('^%s*\\newlabel%s*{([^{}]+)}%s*{{([^{}]*)}{([^{}]*)}')
    if key then
      t.ref[key]=safe_number(num)
      t.pageref[key]=safe_number(page)
    else
      local name,value=line:match('^%s*\\bibcite%s*{([^{}]+)}%s*{([^{}]*)}')
      if name then t.cite[name]=safe_number(value) end
    end
  end
  return t
end

local cache={}
function M.forget(buf)
  local loaded=cache[buf]~=nil
  cache[buf]=nil
  return loaded
end
local function numbers(buf)
  if not buf then return end
  local name=vim.api.nvim_buf_get_name(buf)
  if not name:lower():match('%.tex$') then return end
  local path=name:sub(1,-5)..'.aux'
  local item=cache[buf]
  if not item or item.path~=path then
    item={path=path,data=read_aux(path)}
    cache[buf]=item
  end
  return item.data
end

local function reference(buf,cmd,key)
  if #key>512 or not key:match('^[%w:.,_/%-+ ]+$') then return end
  local index=numbers(buf)
  if cmd=='cite' or cmd=='citep' then
    local items={}
    for id in key:gmatch('[^,]+') do
      id=vim.trim(id)
      items[#items+1]=index and index.cite[id] or id
    end
    if #items>0 then return '['..table.concat(items,', ')..']' end
    return
  end
  if key:find('[, ]') then return end
  local num=index and index[cmd=='pageref' and 'pageref' or 'ref'][key]
  if cmd=='eqref' then return '('..(num or key)..')' end
  return num or '['..key..']'
end

-- Walk only the non-math text. A command inside a math span belongs to
-- the math parser, even if it has the same name as a text command.
local function convert(line,start,last,raw,j,row,buf,depth)
  if depth>8 then return end
  local out={}
  local i=start
  while i<=last do
    local special=line:find('[\\$~{}%%&]',i)
    if not special or special>last then out[#out+1]=line:sub(i,last); break end
    out[#out+1]=line:sub(i,special-1)
    i=special
    local ch=line:sub(i,i)
    local math=raw[j]
    if math and math.first==row and math.inline and math.start_col==i and math.end_col<=last then
      out[#out+1]=line:sub(i,math.end_col)
      i=math.end_col+1;j=j+1
    elseif ch=='~' then
      out[#out+1]=' ';i=i+1
    elseif ch=='\\' then
      local esc=escapes[line:sub(i+1,i+1)]
      if esc then
        out[#out+1]=esc;i=i+2
      else
        local cmd,arg=line:match('^\\(%a+)%*?%s*()%{',i)
        if not cmd or not (refs[cmd] or styles[cmd]) then return end
        local body=line:match('^%b{}',arg)
        if not body or arg+#body-1>last then return end
        local value
        if refs[cmd] then value=reference(buf,cmd,body:sub(2,-2))
        else
          value,j=convert(line,arg+1,arg+#body-2,raw,j,row,buf,depth+1)
          if value and cmd=='textbf' and not value:find('[$*]') then value='**'..value..'**' end
        end
        if not value then return end
        out[#out+1]=value
        i=arg+#body
      end
    else
      -- Comments, unmatched delimiters and alignment marks stay editable.
      return
    end
  end
  return table.concat(out),j
end

function M.line(line,row,raw,j,buf)
  if #line>4096 or line:find('https?://') or line:find('[%z\1-\8\11-\31]') then return end
  local start=line:find('%S')
  if not start or line:sub(start,start)=='%' then return end
  local indent=start-1
  local finish=#line
  local cmd,pos=line:match('^\\(%a+)%*?%s*()',start)
  local level=headings[cmd]
  if level then
    local short=line:match('^%b[]%s*',pos)
    pos=pos+(short and #short or 0)
    local body=line:match('^%b{}',pos)
    if not body then return end
    local tail=vim.trim(line:sub(pos+#body))
    if tail~='' and not tail:match('^\\label%s*{[^{}]+}$') then return end
    start,finish=pos+1,pos+#body-2
  end
  -- Pass the current line's inline entries only. Never consume a math
  -- range belonging to a later line at the same source column.
  local text=convert(line,start,finish,raw,j,row,buf,0)
  if not text or not text:find('%S') or #text>4096 then return end
  local plain=text:gsub('%$[^%$]+%$',''):gsub('\\%((.-)\\%)','')
  if not level and not plain:find('[%a\128-\255]') then return end
  if level then
    return {first=row,last=row,kind='math',format='heading',tex_prose=true,indent=indent,
      source=vim.json.encode({level=level,text=text})}
  end
  return {first=row,last=row,kind='math',format='paragraph',tex_prose=true,indent=indent,
    starts_in_math=raw[j] and raw[j].first==row and raw[j].inline and raw[j].start_col==start or false,source=text}
end
return M
