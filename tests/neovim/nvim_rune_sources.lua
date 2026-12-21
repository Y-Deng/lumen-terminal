-- Run against a staged Rune directory. Do not alter the bundled plugins.
local home = assert(vim.env.LUMEN_HOME)
local join = vim.fs.joinpath
local nv = join(home, "integrations", "nvim")
vim.env.TERM_PROGRAM = "LumenIced"
vim.env.LUMEN_NVIM_PLUGIN = join(nv, "lumen.lua")
vim.env.LUMEN_NVIM_PLUGINS = join(home, "plugins")
vim.env.LUMEN_NVIM_PROFILE = join(nv, "profile")
dofile(join(nv, "bootstrap.lua"))
local path = join(home, "plugins", "lazy.nvim")
vim.opt.rtp:prepend(path)
local source = join(path, "lua", "lazy", "core", "util.lua")
local packed, disk = 0, 0
local from_string, from_file = loadstring, loadfile
loadstring = function(s, name, ...)
  if name and name:find("lazy/core/util.lua", 1, true) then
    packed = packed + 1
    local f = assert(io.open(source, "rb"))
    assert(f:read("*a") == s)
    f:close()
  end
  return from_string(s, name, ...)
end
loadfile = function(s, ...)
  if s:find("lazy/core/util.lua",1,true) then disk = disk + 1 end
  return from_file(s, ...)
end
local loader = package.loaders[2]
assert(type(loader("lazy.core.util")) == "function")
assert(packed == 1 and disk == 0, "Unexpected pack/disk "..packed.."/"..disk)
local temp = vim.fn.tempname()
local dir = join(temp, "lua", "lazy", "core")
vim.fn.mkdir(dir, "p")
vim.fn.writefile({"return 42"}, join(dir,"util.lua"))
vim.opt.rtp:prepend(temp)
assert(loader("lazy.core.util")() == 42)
assert(packed == 1 and disk == 1, "Local module was not respected")
vim.fn.delete(join(dir,"util.lua"))
for _=1,4 do vim.fn.delete(dir,"d"); dir=vim.fs.dirname(dir) end
print("PASS: staged source matches original Lua and a local runtime override takes priority")
