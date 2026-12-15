-- Real helper, isolated scratch directory. Simulate a nearly full shared session
-- without reading any user assets. A different owner must survive every trim.
local uv = vim.uv
local dir = assert(uv.fs_mkdtemp(vim.fn.tempname().."-cache-XXXXXX"))
vim.env.LUMEN_MEDIA_DIR = dir
vim.env.LUMEN_PREVIEW_CACHE_MIB = nil
local broker = dofile('integrations/nvim/math.lua')
local MiB, fg = 1048576, "#ffffff"
local foreign = vim.fs.joinpath(dir, "asset-0123456789abcdefother.lmp")
local function pressure(size)
  local fd = assert(uv.fs_open(foreign, "w", 384))
  assert(uv.fs_ftruncate(fd, size))
  assert(uv.fs_close(fd))
end
local function formula(n)
  return {source = [[\frac{1234567890}{1234567890}]]..string.rep(" ", n), foreground = fg, compact = false}
end
local function get(r) return broker.get(r.source,fg,false) end
local function file(r) return vim.fs.joinpath(dir, assert(get(r).id)) end
local calls, system = 0, vim.system
vim.system = function(cmd,...)
  if cmd[2] == "--math" then calls = calls+1 end
  return system(cmd,...)
end
local function settle(requests, near)
  local function update() broker.prepare(requests, update, near) end
  update()
  assert(vim.wait(20000,function()
    for _,r in ipairs(requests) do
      local item = get(r)
      if not item or not (item.id or item.error) then return false end
    end
    return true
  end,10),"Unsettled preview batch")
end
assert(broker.limit()==256)
local a,b,c,d,e,f,g = formula(1),formula(2),formula(3),formula(4),formula(5),formula(6),formula(7)
settle({a,b,c,d})
local cold, warm, close, pinned = file(c), file(b), file(a), file(d)
local size = assert(uv.fs_stat(cold)).size
assert(size>17624 and get(c).bytes==size and broker.stats()==size*4)
settle({b,d}) -- b is more recent than c, a is close to the viewport.
local near = {}
broker.mark_near(near,a.source,fg,false)
local occupied = 256*MiB-broker.stats()-17624
pressure(occupied)
local before = calls
settle({d,e},near)
assert(get(e).id and calls==before+2, "Quota retry missing or repeated")
assert(not uv.fs_stat(cold) and uv.fs_stat(warm) and uv.fs_stat(close) and file(d)==pinned)
assert(uv.fs_stat(foreign).size==occupied and broker.stats()==size*4)
-- Switch the visible split while a render is in flight. The newest selection wins.
broker.prepare({d,e,f},function() error("stale callback") end,near)
settle({a,b,e,f})
assert(get(f).id and not uv.fs_stat(pinned) and file(b)==warm and file(a)==close)
before = calls
settle({a,b,e,f,g})
assert(get(g).quota and get(g).error:find("LumenCache") and calls==before+1)
for _=1,12 do settle({a,b,e,f,g}) end
assert(calls==before+1, "Protected set caused an endless retry")
settle({a,b,e,g})
assert(get(g).id and file(b)==warm and file(a)==close, "No recovery after scrolling")
broker.reset()
assert(broker.stats()==0 and uv.fs_stat(foreign).size==occupied)
-- Change the actual decoder budget. One byte short must fail, even with ample
-- disk space. Bad settings return to the same default in Lua and Rust.
vim.env.LUMEN_PREVIEW_CACHE_MIB = "16"
pressure(16*MiB-size+1)
settle({a})
assert(get(a).quota and broker.limit()==16)
broker.reset()
vim.env.LUMEN_PREVIEW_CACHE_MIB = "15"
assert(broker.limit()==256)
settle({a})
assert(get(a).id)
broker.reset()
assert(uv.fs_unlink(foreign))
-- Real large equations reach the byte threshold well before the count limit.
vim.env.LUMEN_PREVIEW_CACHE_MIB = "16"
local first, trimmed = nil, false
for n=1,16 do
  local row = string.rep("1234567890",5)
  local r = {source=[[\begin{aligned}]]..string.rep(row..[[\\]],10)..row..[[\end{aligned}]]..string.rep(" ",n),
    foreground=fg, compact=false}
  settle({r})
  assert(get(r).id, get(r).error)
  first = first or file(r)
  if not uv.fs_stat(first) then
    assert(broker.stats()<=12*MiB and uv.fs_stat(file(r)))
    trimmed = true
    break
  end
end
assert(trimmed,"Soft byte cap was never applied")
broker.reset()
-- The two brokers may release each other's idle entries, never active ones.
local media = dofile("integrations/nvim/media.lua")
media.reclaim_math, broker.reclaim_media = broker.reclaim, media.reclaim
local fixture = assert(vim.env.LUMEN_IMAGE_FIXTURES)
local function photo()
  local result, err
  assert(vim.wait(15000,function()
    media.begin_view()
    result,err = media.load("photos/01-red.png",fixture)
    media.finish_view(true)
    return result or (err and err~="Loading preview...")
  end,20))
  assert(result,err)
  return result
end
local image = photo()
media.begin_view(); media.finish_view(true)
pressure(16*MiB-image.bytes-size+1)
settle({a})
assert(get(a).id and not uv.fs_stat(vim.fs.joinpath(dir,image.id)))
local raster = file(a)
settle({})
local replacement = photo()
assert(replacement.id~=image.id and not uv.fs_stat(raster))
media.reset()
broker.reset()
assert(uv.fs_unlink(foreign))
vim.env.TERM_PROGRAM = "LumenIced"
local plugin = dofile("integrations/nvim/lumen.lua").setup()
vim.cmd("LumenCache 512")
assert(broker.limit()==512)
vim.cmd("LumenCache 2049")
assert(broker.limit()==512)
plugin.disable()
assert(uv.fs_rmdir(dir))
print("PASS: preview cache bytes, 17624 remaining, near/LRU, split switch, bounded retries, quota recovery and owner isolation")
