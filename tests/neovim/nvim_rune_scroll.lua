-- Isolated packaged Neovim with real workers. Only intercept its UI transport.
local home=assert(vim.env.LUMEN_HOME)
local dir=vim.fn.tempname()
vim.fn.mkdir(dir,"p")
vim.env.LUMEN_MEDIA_DIR=dir
vim.env.LUMEN_PREVIEW_CACHE_MIB="16"
vim.env.TERM_PROGRAM="LumenIced"
local function bundled(name) return dofile(vim.fs.joinpath(home,"integrations","nvim",name..".lua")) end
local broker=bundled("math")
local r={source=[[\bra{\psi}\slashed{p}\ket{\phi}]],foreground="#ced9ea"}
assert(broker.prime() and broker.warm())
broker.prepare({r},nil,{},true,true)
assert(not broker.get(r.source,r.foreground),"Scrolled view submitted new work")
broker.prepare({r},nil,{})
local function result() return broker.get(r.source,r.foreground) end
assert(vim.wait(8000,function()return result() and result().id end,10),vim.inspect(result()))
local id=result().id
local bytes=result().bytes
broker.prepare({r},nil,{},true,true)
assert(result().id==id and result().vector)
broker.reset()

-- With exactly one asset's worth of space, reject its sibling without
-- losing the successful result, leaking an incomplete file or evicting a
-- different owner. The second request uses an equivalent new source key.
local peer=vim.fs.joinpath(dir,"asset-ffff0123456789abother.lmp")
local fd=assert(vim.uv.fs_open(peer,"w",384))
local occupied=16*1024*1024-bytes
assert(vim.uv.fs_ftruncate(fd,occupied))
assert(vim.uv.fs_close(fd))
local twin={source=r.source.." ",foreground=r.foreground}
local function second() return broker.get(twin.source,twin.foreground) end
broker.prepare({r,twin},nil,{})
assert(vim.wait(8000,function()return second() and second().quota end,10),vim.inspect(second()))
assert(result().vector and result().bytes==bytes and broker.stats()==bytes)
assert(#vim.fn.globpath(dir,"asset-*.lmp",false,true)==2)
broker.reset()
assert(vim.uv.fs_stat(peer).size==occupied)
assert(vim.uv.fs_unlink(peer))

local api=vim.api
local frame
api.nvim_ui_send=function(data)
  local payload=data:match("777;lumen;(.-)\7")
  if payload then frame=vim.json.decode(vim.base64.decode(payload)) end
end
vim.o.columns=118
vim.o.lines=36
vim.o.laststatus=0
vim.wo.number=false
vim.wo.signcolumn="no"
vim.bo.filetype="markdown"
local source={}
for i=1,260 do
  source[#source+1]=""
  source[#source+1]="Paragraph "..i..[[ with $\norm{x}^2$ and $\frac{a}{b}$.]]
end
local buf=api.nvim_get_current_buf()
api.nvim_buf_set_lines(buf,0,-1,false,source)
local plugin=bundled("lumen").setup()
local whole=false
local function find(line)
  for _,b in ipairs(frame and frame.items or {}) do
    local obj=b.object
    if obj and obj.origin:match(":"..line.."$") and
        ((whole and obj.kind=="paragraph" and obj.source==source[line]) or
        (not whole and obj.kind=="math" and obj.source==source[line]:match("%$(.-)%$"))) then
      return frame.images[b.image+1]
    end
  end
end
local function show(row)
  api.nvim_win_set_cursor(0,{row-1,0})
  vim.cmd("normal! zt")
  plugin.refresh({event="WinScrolled"})
end
local function wait_for(line)
  assert(vim.wait(8000,function()return find(line)~=nil end,15),"No current metadata for row "..line)
  local file=find(line)
  assert(file:sub(23,24)=="V7")
  return file
end
local first=wait_for(2)
for _,row in ipairs({66,130,126,200,422,260,130,2}) do show(row);vim.wait(8) end
assert(wait_for(2)==first,"Reverse scroll lost a live cached formula")
show(394)
local old=wait_for(394)
source[394]=[[Edited at the same anchor: $\abs{x+y}$.]]
api.nvim_buf_set_lines(buf,393,394,false,{source[394]})
plugin.refresh()
assert(wait_for(394)~=old,"Edited formula reused stale content")
vim.cmd("vsplit")
show(2)
wait_for(2)
wait_for(394)
-- Both splits share the buffer preference. The paragraph path remains
-- available for reading, and switching back must recover real math anchors.
vim.cmd.LumenProse()
whole=true
wait_for(2)
wait_for(394)
vim.cmd.LumenProse()
whole=false
wait_for(2)
wait_for(394)
assert(vim.deep_equal(source,api.nvim_buf_get_lines(buf,0,-1,false)))
plugin.disable()
api.nvim_exec_autocmds("VimLeavePre",{})
vim.wait(100)
assert(#vim.fn.globpath(dir,"asset-*.lmp",false,true)==0,"Leaked previews")
vim.fn.delete(dir,"d")
print("PASS: defer warm misses, reuse vectors, quota rollback, reverse across pages, edited metadata, split views, prose toggle and cleanup")
