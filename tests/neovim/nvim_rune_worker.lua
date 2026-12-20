-- Run with the staged Windows Rune Neovim, LUMEN_HOME set to its runtime root.
local helper = vim.fs.joinpath(assert(vim.env.LUMEN_HOME), "bin", "lumen-media.exe")
local dir = vim.fn.tempname()
vim.fn.mkdir(dir, "p")
vim.env.LUMEN_MEDIA_DIR = dir
local spawn, launches = vim.system, 0
vim.system = function(argv, ...)
  assert(vim.fs.basename(argv[1]) == "lumen-preview.exe")
  launches = launches + 1
  return spawn(argv, ...)
end
local run, warm = dofile("integrations/nvim/worker.lua")
local function request(json, callback)
  return run({helper, "--math"}, {
    stdin = json, env = {LUMEN_MATH_OWNER = "0123456789abcdef"},
  }, callback)
end
local function read(json)
  local response
  request(json, function(value) response = value end)
  assert(vim.wait(5000, function() return response ~= nil end, 5))
  assert(response.code == 0)
  return vim.json.decode(response.stdout)
end
local good = vim.json.encode({{source = "x+1", foreground = "#ffffff", compact = true}})
local function check()
  local raster = read(good).results[1].id
  assert(raster and vim.uv.fs_stat(vim.fs.joinpath(dir, raster)))
end
check()
assert(read("[]").error)
check()
assert(launches == 1 and warm())
local cancelled = 0
local ticket = request(good, function(value)
  assert(value.code ~= 0)
  cancelled = cancelled + 1
end)
ticket:kill(9)
ticket:wait(1000)
assert(not warm())
check()
assert(cancelled == 1 and launches == 2)
vim.fn.delete(dir, "rf")
print("PASS: preview subprocess reused across bad batch, cancellation delivered once, fresh worker restarted")
