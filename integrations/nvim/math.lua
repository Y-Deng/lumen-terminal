-- Neovim owns rendering requests, measured layout and source concealment.
-- Lumen receives bounded private raster IDs, never LaTeX to interpret (protocol v3).
local M = { generation = 0 }
local run, warm, prime, vector_helper = dofile(vim.fs.joinpath(vim.fs.dirname(debug.getinfo(1,"S").source:sub(2)),"worker.lua"))
M.vector_helper = vector_helper
local display = dofile(vim.fs.joinpath(vim.fs.dirname(debug.getinfo(1, 'S').source:sub(2)), 'metrics.lua'))
local cache, worker, epoch, callback = {}, nil, 0, nil
local resetting=false
local visible, nearby, tick, count, bytes = {}, {}, 0, 0, 0
local MiB = 1024 * 1024
local next_slot = 0
local CACHE_LIMIT, SLOT_COUNT, SLOT_BASE = 384, 480, 0xf0000
local owner = vim.fn.sha256(tostring(vim.uv.hrtime())..":"..vim.fn.getpid()..":"..tostring({})):sub(1,16)
function M.prime() return prime("--math",owner) end
M.warm=warm
local function key(source, foreground, compact,format)
  return (M.font or '')..':'..foreground .. ':'..(format or 'math')..(compact and ":text:" or ":display:") .. source
end
function M.sync_font()
  if not vim.env.LUMEN_MEDIA_DIR then return false end
  local file=vim.fs.joinpath(vim.env.LUMEN_MEDIA_DIR,'display-font.json')
  local f=io.open(file,'r'); if not f then return false end
  local bytes=f:read(2048);f:close()
  local ok,value=pcall(vim.json.decode,bytes or '')
  if not ok or type(value)~='table' or type(value.font)~='string' then return false end
  local font=value.font~='' and value.font or nil
  if M.font==font then return false end
  M.reset();M.font=font;return true
end
local function owned(id)
  return type(id) == "string" and id:match("^asset%-"..owner.."%w+%.lmp$")
end
local function unlink(entry)
  if not entry.id then return true end
  if not owned(entry.id) or not vim.env.LUMEN_MEDIA_DIR then return false end
  local ok, _, code = vim.uv.fs_unlink(vim.fs.joinpath(vim.env.LUMEN_MEDIA_DIR, entry.id))
  return ok or code == "ENOENT"
end
function M.get(source, foreground, compact,format) return cache[key(source, foreground, compact,format)] end
function M.mark_near(set, source, foreground, compact, format)
  set[key(source, foreground, compact, format)] = true
end
function M.limit()
  local env = vim.env.LUMEN_PREVIEW_CACHE_MIB or ""
  local n = env:match("^%+?%d+$") and tonumber(env)
  return n and n >= 16 and n <= 2048 and n or 256
end
function M.stats() return bytes, count end

-- Leave a quarter of the quota for PDFs, images and the next batch. Visible
-- assets may borrow this headroom. Only sort candidates when under pressure.
function M.reclaim(required, slots)
  local soft = M.limit() * MiB * 0.75
  local capacity = CACHE_LIMIT - (slots or 0)
  local freed = 0
  local function enough()
    return count <= capacity and bytes <= soft and freed >= required
  end
  if enough() then return 0 end
  local candidates = {}
  for k, entry in pairs(cache) do
    if not visible[k] and not entry.pending then candidates[#candidates+1] = k end
  end
  table.sort(candidates, function(a,b)
    if nearby[a] ~= nearby[b] then return not nearby[a] end
    return cache[a].used < cache[b].used
  end)
  for _, k in ipairs(candidates) do
    local entry = cache[k]
    if (entry.bytes or count > capacity) and unlink(entry) then
      local size = entry.bytes or 0
      cache[k], count, bytes, freed = nil, count-1, bytes-size, freed+size
      if enough() then break end
    end
  end
  return freed
end

function M.prepare(requests, changed, near, cached_only, defer_warm)
  -- vim.wait() in reset() may dispatch a pending scroll or font refresh.
  if resetting then return end
  callback, nearby = changed, near or {}
  -- A worker may span several scrolls. Its completion must honor the newest
  -- combined viewport, including other splits, even if it started elsewhere.
  local previous = visible
  visible = {}
  for _, r in ipairs(requests) do
    local k = key(r.source, r.foreground, r.compact, r.format)
    visible[k] = true
    if cache[k] then tick = tick+1; cache[k].used = tick end
  end
  local released = false
  for k in pairs(previous) do
    if not visible[k] and cache[k] and cache[k].id then released = true end
    if not visible[k] and cache[k] and cache[k].quota then
      cache[k], count = nil, count-1
    end
  end
  if released then
    for k in pairs(visible) do
      if cache[k] and cache[k].quota and not cache[k].retry then
        cache[k], count = nil, count-1
      end
    end
  end
  if worker or (cached_only and (defer_warm or not warm())) then return end
  local missing = 0
  for k in pairs(visible) do
    if not cache[k] or cache[k].retry then missing = missing+1 end
  end
  if missing==0 then
    M.reclaim(0,0)
    return
  end
  local helper = vim.fs.joinpath(vim.env.LUMEN_HOME or "", "bin", "lumen-media" .. (vim.fn.has("win32") == 1 and ".exe" or ""))
  local unavailable = not vim.env.LUMEN_MEDIA_DIR and "Missing private media directory"
    or (vim.fn.executable(helper) == 0 and "Bundled math renderer is missing")
  local batch, keys, input_bytes, changed_error = {}, {}, 0, false
  M.reclaim(0, math.min(missing, 24))
  for _, r in ipairs(requests) do
    local k = key(r.source, r.foreground, r.compact,r.format)
    local entry = cache[k]
    if (not entry and count < CACHE_LIMIT or entry and entry.retry)
        and #batch < 24 and input_bytes + #r.source < 90000 then
      if not entry then count = count+1 end
      tick = tick+1
      cache[k] = {used=tick, pending=not unavailable, error=unavailable, retried=entry and entry.retry}
      if unavailable then changed_error=true
      else
        keys[#keys+1] = k
        batch[#batch+1] = vim.tbl_extend('force',r,{font=M.font})
        input_bytes = input_bytes+#r.source
      end
    end
  end
  if changed_error then M.generation=M.generation+1; if callback then callback() end end
  if #batch == 0 then return end
  local request_epoch = epoch
  worker = run({helper, "--math"}, {text=true, stdin=vim.json.encode(batch), env={LUMEN_MATH_OWNER=owner}, timeout=21000}, function(result)
    vim.schedule(function()
      local ok, decoded = pcall(vim.json.decode, result.stdout or "")
      local results = ok and decoded and decoded.results or {}
      if request_epoch ~= epoch then
        for _, r in ipairs(results) do unlink(r) end
        return
      end
      worker = nil
      local quota, required, free = {}, 0, nil
      local limit = M.limit() * MiB
      for n, k in ipairs(keys) do
        local r, entry = results[n], cache[k]
        entry.pending = nil
        if result.code == 0 and r and owned(r.id) and type(r.bytes) == "number" and r.bytes > 0
          and type(r.width) == "number" and type(r.height) == "number" and r.width > 0 and r.height > 0 then
          local used = {}; for _, e in pairs(cache) do if e.anchor then used[e.anchor] = true end end
          for _ = 1, SLOT_COUNT do
            local anchor = SLOT_BASE + next_slot * 128; next_slot = (next_slot+1)%SLOT_COUNT
            if not used[anchor] then r.anchor = anchor; break end
          end
          if r.anchor then
            r.used, cache[k], bytes = entry.used, r, bytes+r.bytes
            if free then free = free-r.bytes end
          else unlink(r); entry.error="Inline placement capacity exceeded" end
        elseif r and r.cache_required and r.cache_deficit then
          entry.quota = true
          entry.error = ("预览缓存空间不足（上限 %d MiB），可用 :LumenCache 调整"):format(M.limit())
          if not visible[k] then cache[k], count = nil, count-1
          elseif not entry.retried and r.cache_required <= limit then
            quota[#quota+1] = entry
            required = required + r.cache_required
            -- Failed requests all refer to the same shared free space.
            free = r.cache_required - r.cache_deficit
          end
        else
          if r then unlink(r) end
          entry.error = r and r.error or "Math renderer failed or timed out"
        end
      end
      local needed = math.min(limit,required) - (free or 0)
      local freed = M.reclaim(needed)
      if freed < needed and M.reclaim_media then freed = freed+M.reclaim_media(needed-freed) end
      if freed > 0 then
        -- A single retry through the normal refresh path, only for failures.
        for _, entry in ipairs(quota) do entry.retry, entry.error = true, nil end
      end
      M.generation = M.generation+1
      if callback then callback() end
    end)
  end)
end
-- All math rasters use an 18pt em at 1.5 pixels/pt (27px). Display them at
-- one 18px logical em, regardless of their total bounding-box height.
-- Reserve space for the measured image; never squeeze tall math into one row.
M.scale = display.math_raster_scale
M.baseline = display.text_baseline
-- Small descenders (e.g. D_g) can fit at the same em within one terminal row.
-- Move at most three logical pixels, never shrink the font or crop the raster.
function M.baseline_offset(result, scale)
  scale=scale or M.scale
  if type(result.baseline)~="number" or result.height*scale>display.cell_height then return 0 end
  local top=M.baseline-result.baseline*scale
  local offset=math.max(-top,math.min(0,display.cell_height-top-result.height*scale))
  return math.abs(offset)<=3 and offset or 0
end
function M.measure(result, inline, minimum_rows, scale)
  scale = scale or M.scale
  local padding = inline and 2 or 6
  local rows = math.max(minimum_rows or 1, math.ceil((result.height*scale+padding)/display.cell_height))
  local above = 0
  if inline and type(result.baseline)=="number" then
    local target=M.baseline+M.baseline_offset(result,scale)
    above=math.max(0,math.ceil((result.baseline*scale-target)/display.cell_height))
    -- LuaJIT ceil(-fraction) can return IEEE -0. JSON "-0" is not a u16.
    if above==0 then above=0 end
    rows=math.max(minimum_rows or 1,math.ceil((target+(result.height-result.baseline)*scale-0.000001)/display.cell_height))
  end
  local columns = math.max(1, math.ceil((result.width*scale+padding)/display.cell_width))
  return rows, columns, above
end
function M.text(anchor, cols)
  local cells = {}
  for col = 0, cols-1 do cells[#cells+1] = vim.fn.nr2char(anchor+col) end
  return table.concat(cells)
end
function M.reset()
  if resetting then return end
  resetting=true
  epoch = epoch+1
  if worker then worker:kill(9); worker:wait(1000); worker = nil end
  for _, entry in pairs(cache) do unlink(entry) end
  -- Also reclaim files written by a batch whose exit callback has not run yet.
  -- The random per-Neovim prefix never matches another editor/helper's assets.
  local dir = vim.env.LUMEN_MEDIA_DIR
  local scan = dir and vim.uv.fs_scandir(dir)
  if scan then
    while true do
      local name, kind = vim.uv.fs_scandir_next(scan)
      if not name then break end
      if kind == "file" and name:match("^asset%-"..owner.."%w+%.lmp$") then vim.uv.fs_unlink(vim.fs.joinpath(dir,name)) end
    end
  end
  cache, visible, nearby, count, bytes = {}, {}, {}, 0, 0
  resetting=false
  M.generation = M.generation+1
end
return M
