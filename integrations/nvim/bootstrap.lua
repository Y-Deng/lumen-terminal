-- LumenIced isolated LazyVim entry, before the supplied init.lua.
assert(vim.env.TERM_PROGRAM == "LumenIced", "Use the bundled Lumen launcher")
assert(vim.env.LUMEN_NVIM_PROFILE and vim.env.LUMEN_NVIM_PLUGINS, "Missing isolated runtime")
-- Consume this pane's navigation capability before the user profile launches
-- language servers, build tools or other children.
local navigation = vim.env.LUMEN_NAV_TOKEN
vim.env.LUMEN_NAV_TOKEN = nil
vim.opt.runtimepath = { vim.env.LUMEN_NVIM_PROFILE, vim.env.VIMRUNTIME }
vim.opt.packpath = { vim.env.VIMRUNTIME }
vim.o.exrc = false
-- Restrict module lookup to directories already on runtimepath. The bundled
-- loader indexes their top-level modules without the long Windows filenames
-- used by its on-disk bytecode cache. Keep native search for misses and DLLs.
if vim.fn.has("win32")==1 and vim.env.LUMEN_HOME and vim.fn.executable(vim.env.LUMEN_HOME.."/bin/lumen-preview.exe")==1 then
  local find=vim.loader.find
  -- Cold Windows starts otherwise need hundreds of separate file opens.
  -- Only use the bundle after the normal runtimepath lookup, and only for
  -- matching vendor files. ZIP timestamps can be rounded to two seconds.
  local prefix=vim.fs.normalize(vim.env.LUMEN_NVIM_PLUGINS).."/"
  local function load_sources()
    local f=io.open(vim.env.LUMEN_HOME.."/nvim-sources.pack","rb")
    if not f then return end
    local header=f:read("*l")
    local sources=f:read("*a")
    f:close()
    if not header or not sources then return end
    local ok,index=pcall(vim.json.decode,header)
    if ok and type(index)=="table" then return index,sources end
  end
  local index,sources=load_sources()
  if index then vim.defer_fn(function() index,sources=nil,nil end,4000) end
  local function bundled(path,stat)
    if not index or not stat or path:sub(1,#prefix)~=prefix then return end
    local entry=index[path:sub(#prefix+1)]
    if not entry or entry[2]~=stat.size then return end
    local m=stat.mtime
    local exact=m.sec==entry[3] and m.nsec==entry[4]
    if not exact and not (m.nsec==0 and m.sec==entry[3]-entry[3]%2) then return end
    if entry[1]+entry[2]>#sources then return end
    return loadstring(sources:sub(entry[1]+1,entry[1]+entry[2]),"@"..path,"t")
  end
  local cached_rtp,paths
  table.insert(package.loaders,2,function(name)
    if not name:match("^[%w_%-][%w_.%-]*$") or name:find("..",1,true) then return end
    -- vim.loader.find searches its old runtimepath first and only refreshes
    -- it on a miss. Respect overrides even for previously resolved names.
    if not vim.in_fast_event() and cached_rtp~=vim.go.rtp then
      cached_rtp=vim.go.rtp
      paths=vim.api.nvim_get_runtime_file("",true)
      for i,path in ipairs(paths) do paths[i]=vim.fs.normalize(path) end
    end
    local found=find(name,{rtp=false,paths=paths,patterns={".lua","/init.lua"}})[1]
    if found then
      local chunk=bundled(found.modpath,found.stat) or loadfile(found.modpath)
      if chunk then return chunk end
    end
  end)
end
local lumen = dofile(vim.env.LUMEN_NVIM_PLUGIN)
-- Apply before the first TeX syntax load, even with an existing user profile.
lumen.configure_syntax()
-- Register before the first file is read, not after binary data reaches the TUI.
lumen.install_image_reader()
vim.api.nvim_create_autocmd("VimEnter", { once = true, callback = function()
  lumen.setup()
  dofile(vim.fs.joinpath(vim.fs.dirname(vim.env.LUMEN_NVIM_PLUGIN), "editor.lua")).setup(navigation)
  navigation = nil
end })
