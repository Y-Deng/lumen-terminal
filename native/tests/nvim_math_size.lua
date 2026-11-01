-- Real helper metrics, native extmarks and window layout; no paper edits.
local frames={}
vim.api.nvim_ui_send=function(data)
  local value=data:match('777;lumen;(.-)\7')
  if value then frames[#frames+1]=vim.json.decode(vim.base64.decode(value)) end
end
vim.env.TERM_PROGRAM='LumenIced'
local cache=vim.fn.tempname();vim.fn.mkdir(cache,'p');vim.env.LUMEN_MEDIA_DIR=cache
vim.o.columns=120;vim.o.lines=45;vim.o.laststatus=0
vim.wo.number=false;vim.wo.signcolumn='no'
local source=vim.fn.readfile('native/examples/consistent-size.tex')
vim.api.nvim_buf_set_lines(0,0,-1,false,source);vim.bo.filetype='tex'
local buf=vim.api.nvim_get_current_buf();local tick=vim.api.nvim_buf_get_changedtick(buf)
local plugin=dofile('native/integrations/nvim/lumen.lua').setup()
local function ready()
  plugin.refresh()
  assert(vim.wait(15000,function()return #frames>0 and #frames[#frames].items==5 end,20),'Missing measured formulas')
  return frames[#frames]
end
local frame=ready()
local function metrics(item)
  local f=assert(io.open(vim.fs.joinpath(cache,frame.images[item.image+1]),'rb'))
  local bytes=f:read('*a');f:close()
  -- Public cache reader is Rust-owned; the Lua broker also exposes the dimensions
  -- through its actual helper response below. Do not duplicate the cache format.
  assert(#bytes>100)
end
for _,item in ipairs(frame.items) do
  assert(item.raster_scale==2/3,'Formula font size varies by source structure')
  assert(item.height>=1 and item.height<=8)
  metrics(item)
end
assert(frame.items[2].height+frame.items[2].above>1,'Radical with superscripts was squeezed into one row')
local first=vim.deepcopy(frame.items)
vim.cmd('LumenInlineRows 7');frame=ready()
assert(vim.wait(2000,function()
  frame=frames[#frames]
  for _,item in ipairs(frame.items) do if item.height<7 then return false end end
  return true
end,20))
for n,item in ipairs(frame.items) do
  assert(item.width==first[n].width and item.raster_scale==first[n].raster_scale,
    'Adding whitespace enlarged the formula font')
end
vim.cmd('LumenInlineRows 0');ready()
local broker=dofile('native/integrations/nvim/math.lua')
local sub_rows,_,sub_above=broker.measure({width=25,height=19,baseline=12.441},true,1)
assert(sub_rows==1 and vim.json.encode(sub_above)=='0','Compact subscripts must fit one row and never emit signed zero')
local paren_rows,_,paren_above=broker.measure({width=255,height=28,baseline=20.8197},true,1)
assert(paren_rows==1 and paren_above==0,'Parenthesized reaction fits one row at its actual baseline')
local descender={width=30,height=29,baseline=18.44099998474121}
local desc_rows,_,desc_above=broker.measure(descender,true,1)
local shift=broker.baseline_offset(descender)
assert(desc_rows==1 and desc_above==0 and shift<0 and shift>=-3,
  'D_g unnecessarily detached from a wrapped paragraph')
local top=broker.baseline+shift-descender.baseline*broker.scale
assert(top>=0 and top+descender.height*broker.scale<=20.000001,'Descender ink clipped')
assert(broker.baseline_offset({height=57,baseline=37.517})==0,'Tall formula baseline was shifted')
local requests={}
for _,block in ipairs(plugin.scan_lines(source,'tex')) do
  requests[#requests+1]={source=block.source,foreground='#ffffff',compact=not plugin.expanded_math(block.source)}
end
broker.prepare(requests,function()end)
assert(vim.wait(15000,function()
  for _,r in ipairs(requests) do
    local a=broker.get(r.source,r.foreground,r.compact)
    if not a or not a.id then return false end
  end
  return true
end,20))
for n,r in ipairs(requests) do
  local asset=broker.get(r.source,r.foreground,r.compact)
  local rows,cols,above=broker.measure(asset,true,1)
  assert(first[n].height==rows and first[n].above==above and first[n].width==cols,'Reservations do not match actual raster metrics')
  assert(math.abs(first[n].baseline-asset.baseline)<0.0001,'Baseline changed through JSON transport')
  local top=broker.baseline+broker.baseline_offset(asset)-asset.baseline*broker.scale
  assert(top>=-above*20 and top+asset.height*broker.scale<=rows*20 and cols*9-2>=asset.width*broker.scale)
end
vim.cmd('vsplit');ready()
for _,item in ipairs(frames[#frames].items) do assert(item.raster_scale==2/3) end
assert(vim.api.nvim_buf_get_changedtick(buf)==tick and vim.deep_equal(source,vim.api.nvim_buf_get_lines(buf,0,-1,false)))
plugin.disable();broker.reset();vim.api.nvim_exec_autocmds('VimLeavePre',{});vim.wait(100)
assert(#vim.fn.glob(cache..'/*.lmp',false,true)==0);vim.fn.delete(cache,'d')
print('PASS: consistent math em, measured radical/sum/fraction/integral sizes, row padding and splits; source unchanged')
