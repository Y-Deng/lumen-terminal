-- Neovim owns rendering requests, measured layout and source concealment.
-- Lumen receives bounded private raster IDs, never LaTeX to interpret (protocol v3).
local M = { generation = 0 }
local display = dofile(vim.fs.joinpath(vim.fs.dirname(debug.getinfo(1, 'S').source:sub(2)), 'metrics.lua'))
local cache, order, worker, epoch, callback = {}, {}, nil, 0, nil
local next_slot = 0
local CACHE_LIMIT, SLOT_COUNT, SLOT_BASE = 384, 480, 0xf0000
local owner = vim.fn.sha256(tostring(vim.uv.hrtime())..":"..vim.fn.getpid()..":"..tostring({})):sub(1,16)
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
local function unlink(entry)
  if entry and entry.id and vim.env.LUMEN_MEDIA_DIR then
    vim.uv.fs_unlink(vim.fs.joinpath(vim.env.LUMEN_MEDIA_DIR, entry.id))
  end
end
function M.get(source, foreground, compact,format) return cache[key(source, foreground, compact,format)] end
function M.prepare(requests, changed)
  callback = changed
  if worker then return end
  local helper = vim.fs.joinpath(vim.env.LUMEN_HOME or "", "bin", "lumen-media" .. (vim.fn.has("win32") == 1 and ".exe" or ""))
  local unavailable = not vim.env.LUMEN_MEDIA_DIR and "Missing private media directory"
    or (vim.fn.executable(helper) == 0 and "Bundled math renderer is missing")
  local batch, keys, wanted, bytes, changed_error = {}, {}, {}, 0, false
  for _, r in ipairs(requests) do wanted[key(r.source, r.foreground, r.compact,r.format)] = true end
  for _, r in ipairs(requests) do
    local k = key(r.source, r.foreground, r.compact,r.format)
    if not cache[k] and #batch < 24 and bytes + #r.source < 90000 then
      -- Evict only entries not used by this visible frame. Never churn a visible asset.
      while #order >= CACHE_LIMIT do
        local victim
        for n, old in ipairs(order) do if not wanted[old] then victim = n; break end end
        if not victim then break end
        local old = table.remove(order, victim); unlink(cache[old]); cache[old] = nil
      end
      if #order < CACHE_LIMIT then
        cache[k] = unavailable and {error=unavailable} or {}
        order[#order+1] = k
        if unavailable then changed_error=true
        else keys[#keys+1] = k; local request=vim.tbl_extend('force',r,{font=M.font});batch[#batch+1] = request; bytes=bytes+#r.source end
      end
    end
  end
  if changed_error then M.generation=M.generation+1; if callback then callback() end end
  if #batch == 0 then return end
  local request_epoch = epoch
  worker = vim.system({helper, "--math"}, {text=true, stdin=vim.json.encode(batch), env={LUMEN_MATH_OWNER=owner}, timeout=21000}, function(result)
    vim.schedule(function()
      local ok, decoded = pcall(vim.json.decode, result.stdout or "")
      local results = ok and decoded and decoded.results or {}
      if request_epoch ~= epoch then
        for _, r in ipairs(results) do if type(r.id) == "string" and r.id:match("^asset%-%w+%.lmp$") then unlink(r) end end
        return
      end
      worker = nil
      for n, k in ipairs(keys) do
        local r = results[n]
        if result.code == 0 and r and type(r.id) == "string" and r.id:match("^asset%-%w+%.lmp$")
          and type(r.width) == "number" and type(r.height) == "number" and r.width > 0 and r.height > 0 then
          -- A slot is a 128-character private-use range. Each character encodes
          -- its horizontal pixel slice; wraps and horizontal scrolling remain exact.
          local used = {}; for _, e in pairs(cache) do if e.anchor then used[e.anchor] = true end end
          for _ = 1, SLOT_COUNT do
            local anchor = SLOT_BASE + next_slot * 128; next_slot = (next_slot+1)%SLOT_COUNT
            if not used[anchor] then r.anchor = anchor; break end
          end
          if r.anchor then cache[k] = r
          else unlink(r); cache[k]={error="Inline placement capacity exceeded"} end
        else cache[k] = {error=r and r.error or "Math renderer failed or timed out"} end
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
  cache = {}; order = {}; M.generation = M.generation+1
end
return M
