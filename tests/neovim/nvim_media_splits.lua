-- Real decoder with a headless Neovim UI transport. Two document buffers share one cache.
local fixture = assert(vim.env.LUMEN_IMAGE_FIXTURES)
local dir = assert(vim.uv.fs_mkdtemp(vim.fn.tempname() .. "-media-splits-XXXXXX"))
local assets = vim.fs.joinpath(dir, "media")
assert(vim.uv.fs_mkdir(assets, 448))
vim.env.LUMEN_MEDIA_DIR = assets
vim.env.TERM_PROGRAM = "LumenIced"
vim.o.laststatus, vim.o.showmode, vim.o.wrap = 0, false, false

local source = vim.fs.joinpath(fixture, "photos/01-red.png")
local function image_path(n) return vim.fs.joinpath(dir, "image-" .. n .. ".png") end
for n = 1, 9 do assert(vim.uv.fs_copyfile(source, image_path(n))) end
local function document(name, first, last)
  local lines = { "Paper", "" }
  for n = first, last do lines[#lines + 1] = "![plot](image-" .. n .. ".png)" end
  for _ = 1, 3000 do lines[#lines + 1] = "The experiment records the fitted distribution." end
  local buf = vim.api.nvim_get_current_buf()
  vim.api.nvim_buf_set_name(buf, vim.fs.joinpath(dir, name .. ".md"))
  vim.bo[buf].filetype = "markdown"
  vim.api.nvim_buf_set_lines(buf, 0, -1, false, lines)
  vim.api.nvim_win_set_cursor(0, { 1, 0 })
  return buf, vim.api.nvim_buf_get_changedtick(buf)
end

local first, first_tick = document("left", 1, 4)
vim.cmd.vnew()
local second, second_tick = document("right", 5, 9)
vim.cmd.redraw()
local counts = {}
-- Count actual requests at the decoder boundary. Rune reuses the preview
-- process, so intercepting only vim.system misses all of its image requests.
local load_module = dofile
dofile = function(filename)
  if vim.fs.basename(filename)~="worker.lua" then return load_module(filename) end
  local run,warm,prime,vector_helper=load_module(filename)
  local function counted(argv,opts,callback)
    if not opts.stdin then
      local basename = vim.fs.basename(argv[2])
      counts[basename] = (counts[basename] or 0) + 1
    end
    return run(argv,opts,callback)
  end
  return counted,warm,prime,vector_helper
end
local frames
vim.api.nvim_ui_send = function(data)
  local payload = data:match("777;lumen;(.-)\7")
  if not payload then return end
  local ok, decoded = pcall(vim.json.decode, vim.base64.decode(payload))
  if ok and decoded.items then frames = decoded end
end
local function images()
  return vim.tbl_filter(function(item) return item.kind == "image" end, (frames or {}).items or {})
end
local plugin = dofile("integrations/nvim/lumen.lua")
dofile = load_module
local scans = 0
local scan = plugin.scan_lines
plugin.scan_lines = function(...)
  scans = scans + 1
  return scan(...)
end
plugin.install_image_reader()
plugin.setup({ image_rows = 1 })
assert(vim.wait(22000, function() return #images() == 9 end, 25), "All nine split images must stay visible")
vim.wait(1500, function() return false end, 25)
assert(#images() == 9 and scans == 2, "Media refresh must not rescan either document")
for n = 1, 9 do assert(counts["image-" .. n .. ".png"] == 1, "Visible image was decoded again") end
assert(vim.api.nvim_buf_get_changedtick(first) == first_tick and vim.api.nvim_buf_get_changedtick(second) == second_tick)

local old = vim.deepcopy(frames.images)
local stamp = assert(vim.uv.fs_stat(image_path(1)))
assert(vim.uv.fs_utime(image_path(1), stamp.atime.sec, stamp.mtime.sec + 3))
assert(vim.wait(10000, function()
  return #images() == 9 and not vim.deep_equal(old, frames.images)
end, 25), "Only the revised image must refresh")
assert(scans == 2 and counts["image-1.png"] == 2)
for n = 2, 9 do assert(counts["image-" .. n .. ".png"] == 1) end

plugin.disable()
assert(#vim.fn.glob(assets .. "/*.lmp", false, true) <= 8, "Inactive cache must remain bounded")
print("PASS: nine visible images across splits, zero repeat scans/decodes, one revision reload, bounded inactive cache")
