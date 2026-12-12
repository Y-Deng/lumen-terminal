-- Bounded TeX source recognition; never executes macros or edits the buffer.
local M={}
local tikz=dofile(vim.fs.joinpath(vim.fs.dirname(debug.getinfo(1,"S").source:sub(2)),"tikz.lua"))
local function escaped(s,i)
  local n=0;while i>1 and s:sub(i-1,i-1)=='\\' do n=n+1;i=i-1 end
  return n%2==1
end
function M.comment(s)
  for i=1,#s do if s:sub(i,i)=='%' and not escaped(s,i) then return s:sub(1,i-1) end end
  return s
end
local function strip_labels(s)
  return (s:gsub('\\label%s*(%b{})',''):gsub('\\nonumber%f[^%a]',''):gsub('\\notag%f[^%a]',''))
end
function M.table_source(body,spec)
  if not spec:match('^[lcr|%s]+$') then return nil,'Only l/c/r tabular columns are supported' end
  local align={};for c in spec:gmatch('[lcr]') do align[#align+1]=c end
  if #align<1 or #align>12 then return nil,'Table column limit (1..12)' end
  body=body:gsub('\\[hH]line',''):gsub('\\toprule',''):gsub('\\midrule',''):gsub('\\bottomrule','')
    :gsub('\\cline%s*(%b{})','')
  local rows,row,cell,depth={}, {}, {}, 0
  local function finish_cell() row[#row+1]=vim.trim(table.concat(cell));cell={} end
  local function finish_row()
    finish_cell()
    if #row>1 or row[1]~='' then
      if #row~=#align then return false end
      rows[#rows+1]=row
    end
    row={};return true
  end
  local i=1
  while i<=#body do
    local c=body:sub(i,i)
    if depth==0 and body:sub(i,i+1)=='\\\\' then
      if not finish_row() then return nil,'Table row has a different column count' end
      i=i+2
      local space=body:match('^%s*%b[]',i);if space then i=i+#space end
    elseif depth==0 and c=='&' and not escaped(body,i) then finish_cell();i=i+1
    else
      if not escaped(body,i) then if c=='{' then depth=depth+1 elseif c=='}' then depth=depth-1 end end
      if depth<0 or depth>32 then return nil,'Table nesting limit' end
      cell[#cell+1]=c;i=i+1
    end
  end
  if depth~=0 or not finish_row() then return nil,'Unbalanced table or column count' end
  if #rows==0 or #rows>40 then return nil,'Table row limit (1..40)' end
  return vim.json.encode({align=align,rows=rows})
end
function M.scan(lines,inline_scan)
  local clean={};for n,line in ipairs(lines) do clean[n]=M.comment(line) end
  local blocks,paths,i={}, {''}, 1
  local libraries
  local environments={equation=true,displaymath=true,align=true,gather=true,multline=true,eqnarray=true}
  local skips={verbatim=true,Verbatim=true,lstlisting=true,minted=true,comment=true}
  local figure_first,figure_last
  while i<=#clean do
    local line=clean[i]
    local graph=line:match('\\graphicspath%s*(%b{})')
    if graph then for path in graph:sub(2,-2):gmatch('%b{}') do paths[#paths+1]=path:sub(2,-2) end end
    if line:match('\\begin%s*{figure%*?}') then
      figure_first=i;figure_last=i
      for n=i,math.min(#clean,i+200) do if clean[n]:match('\\end%s*{figure%*?}') then figure_last=n;break end end
    end
    local env=line:match('^%s*\\begin%s*{([%a%*]+)}')
    local base=env and env:gsub('%*$','')
    if env and (environments[base] or skips[base] or base=='tabular' or base=='tikzpicture') then
      local ending,parts=i,{}
      local opener='\\begin%s*{'..env:gsub('%*','%%*')..'}'
      local closer='\\end%s*{'..env:gsub('%*','%%*')..'}'
      local first=line:gsub('^%s*'..opener,'',1)
      while ending<=#clean and ending-i<=200 do
        local content=ending==i and first or clean[ending]
        local at=content:find(closer)
        parts[#parts+1]=at and content:sub(1,at-1) or content
        if at then break end
        ending=ending+1
      end
      if ending<=#clean and ending-i<=200 then
        if not skips[base] then
          local body=strip_labels(table.concat(parts,'\n'))
          local block={kind='math',first=i,last=ending,source=body}
          if base=='tabular' then
            local spec=body:match('^%s*(%b{})')
            if spec then
              body=body:gsub('^%s*%b{}','',1)
              block.source,block.error=M.table_source(body,spec:sub(2,-2));block.format='table'
            else block.error='Tabular needs a column specification' end
          elseif base=='tikzpicture' then
            local start_byte=line:find(opener)
            local _,end_byte=clean[ending]:find(closer,start_byte and ending==i and start_byte or 1)
            local source
            if ending==i then source=line:sub(start_byte,end_byte)
            else
              local diagram={lines[i]:sub(start_byte)}
              for n=i+1,ending-1 do diagram[#diagram+1]=lines[n] end
              diagram[#diagram+1]=lines[ending]:sub(1,end_byte)
              source=table.concat(diagram,'\n')
            end
            libraries=libraries or tikz.libraries(table.concat(clean,'\n'))
            block={kind='image',first=i,last=ending,tikz=source,libraries=libraries}
          elseif base=='align' or base=='eqnarray' then block.source='\\begin{aligned}'..body..'\\end{aligned}'
          end
          if block.source and #block.source>4096 then block.error='TeX preview input limit (4096 bytes)' end
          blocks[#blocks+1]=block
        end
        i=ending
      end
    else
      local single=line:match('^%s*%$%$(.-)%$%$%s*$') or line:match('^%s*\\%[(.-)\\%]%s*$')
      if single then blocks[#blocks+1]={kind='math',first=i,last=i,source=strip_labels(single)}
      elseif vim.trim(line)=='$$' or vim.trim(line)=='\\[' then
        local close=vim.trim(line)=='$$' and '$$' or '\\]'
        local ending=i+1
        while ending<=#clean and ending-i<=200 and vim.trim(clean[ending])~=close do ending=ending+1 end
        if ending<=#clean and ending-i<=200 then
          blocks[#blocks+1]={kind='math',first=i,last=ending,source=strip_labels(table.concat(clean,'\n',i+1,ending-1))};i=ending
        end
      else
        local graphic=line:match('\\includegraphics%*?%s*(.*)')
        if graphic then
          local opts=graphic:match('^%b[]') or ''
          local path=graphic:sub(#opts+1):match('^%s*(%b{})')
          if path then blocks[#blocks+1]={kind='image',first=i,last=i,path=path:sub(2,-2),
            tex_paths=vim.deepcopy(paths),page=tonumber(opts:match('page%s*=%s*(%d+)')) or 1,
            edit_first=figure_first or i,edit_last=figure_last or i} end
        else inline_scan(line,i,blocks) end
      end
    end
    if figure_last and i>=figure_last then figure_first=nil;figure_last=nil end
    i=i+1
  end
  return blocks
end
function M.image_path(block,directory,resolve)
  if block.path:find('\\',1,true) then return nil,'TeX image path macros are not supported' end
  local extensions=block.path:match('%.[^/%.]+$') and {''} or {'.pdf','.png','.jpg','.jpeg','.webp','.gif'}
  for _,prefix in ipairs(block.tex_paths or {''}) do
    for _,ext in ipairs(extensions) do
      local path=prefix..block.path..ext
      local real=resolve(path,directory)
      if real then return real end
    end
  end
  return nil,'Missing or unsupported local TeX image (PNG/JPEG/WebP/GIF/PDF)'
end
return M
