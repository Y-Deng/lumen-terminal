-- Installed Rune runtime, no user profile. Exercise real executables as well
-- as incomplete installs. Never rename or chmod files in the runtime.
local join=vim.fs.joinpath
local home=assert(vim.env.LUMEN_HOME)
local win=vim.fn.has("win32")==1
local suffix=win and ".exe" or ""
local function path(root,tool) return join(root,"bin",tool..suffix) end
local function bundled(file)
  return dofile(join(home,"integrations","nvim",file..".lua"))
end
local scratch=vim.fn.tempname()
assert(vim.fn.mkdir(join(scratch,"bin"),"p")==1)
vim.env.LUMEN_MEDIA_DIR=scratch
vim.env.LUMEN_RASTER_ONLY=nil
local run,warm,prime,helper=bundled("worker")
assert(helper()==path(home,"lumen-preview"),"vector helper not executable")
local text={"Ordinary plain text and 中文.", "Mixed $x$ text."}
local function local_only()
  assert(not helper() and not prime("--math") and not warm())
  vim.g.lumen_prose=1
  local blocks=bundled("lumen").preview_blocks(text,"markdown",vim.api.nvim_get_current_buf())
  assert(#blocks==1 and blocks[1].source=="x" and blocks[1].inline,vim.inspect(blocks))
  vim.g.lumen_prose=nil
end
local function raster()
  local response
  run({path(vim.env.LUMEN_HOME,"lumen-media"),"--math"},{
    stdin=vim.json.encode({{source="x",foreground="#ffffff",compact=true}}),
    env={LUMEN_MATH_OWNER="0123456789abcdef"},
  },function(r) response=r end)
  assert(vim.wait(12000,function() return response~=nil end,10))
  assert(response.code==0,response.stderr)
  local result=vim.json.decode(response.stdout).results[1]
  assert(result.id and not result.vector and not warm(),vim.inspect(result))
  assert(vim.uv.fs_stat(join(scratch,result.id)))
end

vim.env.LUMEN_RASTER_ONLY="1"
local_only()
raster()
vim.env.LUMEN_RASTER_ONLY=nil
vim.env.LUMEN_HOME=scratch
local_only() -- both tools missing
vim.fn.writefile({"placeholder"},join(scratch,"Lumen-Rune.exe"))
local_only() -- the host executable does not imply vector support
local preview=path(scratch,"lumen-preview")
assert(vim.uv.fs_copyfile(path(home,"lumen-preview"),preview))
local_only() -- missing lumen-media
assert(vim.uv.fs_unlink(preview))
assert(vim.uv.fs_copyfile(path(home,"lumen-media"),path(scratch,"lumen-media")))
local_only() -- missing preview
assert(vim.uv.fs_unlink(join(scratch,"Lumen-Rune.exe")))
local_only() -- Iced inventory, media only
raster()
if not win then
  vim.fn.writefile({"not executable"},preview)
  assert(vim.uv.fs_chmod(preview,420)) -- 0644
  local_only()
  assert(vim.uv.fs_unlink(preview))
end
assert(vim.uv.fs_copyfile(path(home,"lumen-preview"),preview))
assert(helper()==preview,"a host outside the runtime should not disable vectors")
vim.env.LUMEN_HOME=home
assert(vim.fn.delete(scratch,"rf")==0)
print("PASS: executable helpers, missing and media-only inventories, raster fallback, host-independent vectors")
