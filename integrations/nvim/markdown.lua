-- Bounded Markdown blocks. Text goes through JSON, never executable Typst.
local M={}
local function cells(line)
  line=vim.trim(line)
  if not line:find('|',1,true) then return nil end
  local result,part,code={},'',nil
  local i=1
  if line:sub(1,1)=='|' then i=2 end
  while i<=#line do
    local c=line:sub(i,i)
    if c=='\\' and line:sub(i+1,i+1)=='|' then part=part..'|';i=i+2
    elseif c=='`' then
      local ticks=line:match('^`+',i)
      if code==ticks then code=nil elseif not code then code=ticks end
      part=part..ticks;i=i+#ticks
    elseif c=='|' and not code then
      result[#result+1]=vim.trim(part);part='';i=i+1
    else part=part..c;i=i+1 end
  end
  if part~='' or line:sub(-1)~='|' then result[#result+1]=vim.trim(part) end
  return result
end
function M.table_at(lines,row)
  local header=cells(lines[row] or '')
  local separator=cells(lines[row+1] or '')
  if not header or not separator or #header~=#separator or #header==0 then return end
  local align={}
  for _,c in ipairs(separator) do
    if not c:match('^:?-+:?$') then return end
    align[#align+1]=c:match('^:.*:$') and 'c' or c:match(':$') and 'r' or 'l'
  end
  local rows,last={header},row+1
  while last<#lines do
    local body=cells(lines[last+1])
    if not body or #body~=#header then break end
    rows[#rows+1]=body;last=last+1
  end
  return {kind='math',first=row,last=last,format='table',
    source=vim.json.encode({align=align,rows=rows,markdown=true})}
end
function M.heading(line,row)
  local hashes,text=line:match('^%s*(#+)%s+(.+)$')
  if not hashes or #hashes>6 then return end
  text=text:gsub('%s+#+%s*$','')
  return {kind='math',first=row,last=row,format='heading',
    source=vim.json.encode({level=#hashes,text=text})}
end
return M
