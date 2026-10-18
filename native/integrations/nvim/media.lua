-- Local preview broker: explicit argv, one cancellable worker, private session cache.
local M = { generation = 0 }
local viewers, cache, order, worker, refresh, closing = {}, {}, {}, nil, nil, false
local epoch = 0
local uv = vim.uv
local function changed() M.generation = M.generation + 1; if refresh then refresh() end end
function M.supported(path) return path:lower():match("%.(.-)$") and vim.tbl_contains({"png","jpg","jpeg","webp","gif","pdf"}, path:lower():match("%.([^.]*)$")) end
function M.resolve(path, directory)
  if type(path) ~= "string" or #path > 4096 or path:find("%z") or path:find("://",1,true)
    or path:match("^[/\\][/\\]") or not M.supported(path) then return nil, "Unsupported local preview path" end
  if directory then
    if path:match("^[/\\]") or path:match("^%a:") then return nil, "Use a relative image path" end
    path = vim.fs.joinpath(directory, path)
  end
  local real = uv.fs_realpath(path)
  if not real or real:match("^[/\\][/\\]") then return nil, "Missing local image/PDF" end
  if directory then
    local root = uv.fs_realpath(directory)
    if not root then return nil, "Missing document directory" end
    local prefix, value = vim.fs.normalize(root) .. "/", vim.fs.normalize(real)
    if vim.fn.has("win32") == 1 then prefix, value = prefix:lower(), value:lower() end
    if value:sub(1,#prefix) ~= prefix then return nil, "Image is outside the document directory" end
  end
  local stat = uv.fs_stat(real)
  local max = real:lower():match("%.pdf$") and 64 or 32
  if not stat or stat.type ~= "file" or stat.size <= 0 or stat.size > max*1024*1024 then return nil, "File limit: " .. max .. " MiB" end
  return real
end
local function unlink(entry)
  if entry and entry.result and vim.env.LUMEN_MEDIA_DIR then
    local id = entry.result.id
    if id and id:match("^asset%-%w+%.lmp$") then uv.fs_unlink(vim.fs.joinpath(vim.env.LUMEN_MEDIA_DIR,id)) end
  end
end
local function status(real, page, entry)
  for buf,v in pairs(viewers) do
    if vim.api.nvim_buf_is_valid(buf) and v.path == real and v.page == page then
      local info=entry.result and entry.result.info
      local label=entry.error or (info and ("Page " .. info.page .. "/" .. info.pages .. " | " .. info.source_width .. "x" .. info.source_height .. " | +/- zoom, hjkl pan, 0 fit, Space pause, [/] page"))
      v.info=info
      if label and v.status ~= label then
        v.status=label;vim.bo[buf].modifiable=true
        vim.api.nvim_buf_set_lines(buf,1,2,false,{label})
        vim.bo[buf].modified=false;vim.bo[buf].modifiable=false
      end
    end
  end
end
function M.load(path, directory, page)
  local real, err = M.resolve(path, directory)
  if not real then return nil, err end
  local key = real .. "\0" .. (page or 1)
  if cache[key] then status(real,page or 1,cache[key]); return cache[key].result, cache[key].error end
  if worker then return nil, "Loading preview..." end
  if not vim.env.LUMEN_MEDIA_DIR then status(real,page or 1,{error="Run Neovim inside Lumen Iced"}); return nil, "Run Neovim inside Lumen Iced" end
  local helper = vim.fs.joinpath(vim.env.LUMEN_HOME or "", "bin", "lumen-media.exe")
  if vim.fn.executable(helper) == 0 then status(real,page or 1,{error="Missing lumen-media.exe; extract the full package"}); return nil, "Missing lumen-media.exe; extract the full package" end
  local entry = {}; cache[key] = entry
  local request_epoch = epoch
  worker = vim.system({helper, real, tostring(page or 1)}, {text=true, timeout=21000}, function(result)
    vim.schedule(function()
      if request_epoch == epoch then worker = nil end
      local ok, decoded = pcall(vim.json.decode, result.stdout or "")
      if ok and decoded and decoded.id and decoded.id:match("^asset%-%w+%.lmp$") and decoded.info and result.code == 0 then
        entry.result = decoded
      else entry.error = ok and decoded and decoded.error or "Preview decoder failed or timed out" end
      if closing or request_epoch ~= epoch then unlink(entry); return end
      order[#order+1] = key
      while #order > 8 do local old=table.remove(order,1); unlink(cache[old]); cache[old]=nil end
      status(real,page or 1,entry)
      changed()
    end)
  end)
  return nil, "Loading preview..."
end
function M.viewer(buf) return viewers[buf] end
function M.block(buf)
  local v = viewers[buf]
  if v then return {kind="image",first=3,last=3,path=v.path,direct=true,page=v.page} end
end
local function adjust(what, value)
  local v = viewers[vim.api.nvim_get_current_buf()]
  if what == "zoom" then
    if v then v.zoom=math.max(0.25,math.min(8,value)); v.x=0;v.y=0
    else vim.b.lumen_image_zoom=math.max(0.25,math.min(4,value)) end
  elseif v and what == "pan" then v.x=math.max(0,math.min(1,v.x+value[1]));v.y=math.max(0,math.min(1,v.y+value[2]))
  elseif v and what == "pause" then v.paused=not v.paused
  elseif v and what == "page" then
    local target=value == "next" and v.page+1 or (value == "prev" and v.page-1 or tonumber(value))
    if target and target%1==0 and target>=1 and target<=1000000 and (not v.info or target<=v.info.pages) then v.page=target else vim.notify("Lumen: PDF page is out of range",vim.log.levels.WARN) end
  end
  changed()
end
function M.install(callback)
  refresh=callback
  local group=vim.api.nvim_create_augroup("LumenLocalImages",{clear=true})
  vim.api.nvim_create_autocmd("BufReadCmd",{group=group,pattern={"*.[pP][nN][gG]","*.[jJ][pP][gG]","*.[jJ][pP][eE][gG]","*.[wW][eE][bB][pP]","*.[gG][iI][fF]","*.[pP][dD][fF]"},callback=function(args)
    local path=vim.api.nvim_buf_get_name(args.buf)
    local real,err=M.resolve(path)
    viewers[args.buf]={path=real or path,page=1,zoom=1,x=0,y=0,paused=false}
    vim.bo[args.buf].modifiable=true
    vim.api.nvim_buf_set_lines(args.buf,0,-1,false,{"Lumen preview: " .. vim.fn.fnamemodify(path,":t"),err or "Loading preview...","[native preview]"})
    vim.bo[args.buf].buftype="nofile";vim.bo[args.buf].bufhidden="hide";vim.bo[args.buf].swapfile=false
    vim.bo[args.buf].filetype="lumenimage";vim.bo[args.buf].modified=false;vim.bo[args.buf].modifiable=false;vim.bo[args.buf].readonly=true
    local map=function(key,fn) vim.keymap.set("n",key,fn,{buffer=args.buf,silent=true}) end
    map("+",function() adjust("zoom",viewers[args.buf].zoom*1.25) end)
    map("-",function() adjust("zoom",viewers[args.buf].zoom/1.25) end)
    map("0",function() adjust("zoom",1) end)
    for key,delta in pairs({h={-0.1,0},j={0,0.1},k={0,-0.1},l={0.1,0},["<Down>"]={0,0.1},["<Up>"]={0,-0.1},["<Left>"]={-0.1,0},["<Right>"]={0.1,0},["<ScrollWheelDown>"]={0,0.1},["<ScrollWheelUp>"]={0,-0.1}}) do map(key,function() adjust("pan",delta) end) end
    map("<Space>",function() adjust("pause") end)
    map("]",function() adjust("page","next") end);map("[",function() adjust("page","prev") end)
    map("q",function() vim.cmd("quit") end)
    changed()
  end})
  vim.api.nvim_create_autocmd("BufWipeout",{group=group,callback=function(a) viewers[a.buf]=nil end})
  vim.api.nvim_create_autocmd("VimLeavePre",{group=group,callback=function()
    closing=true;if worker then worker:kill(9) end
    for _,entry in pairs(cache) do unlink(entry) end
  end})
end
function M.reset()
  epoch=epoch+1
  if worker then worker:kill(9); worker=nil end
  for _,entry in pairs(cache) do unlink(entry) end
  cache={};order={};changed()
end
function M.setup()
  vim.api.nvim_create_user_command("LumenZoom",function(a)
    local n=tonumber(a.args);if n and n>=25 and n<=800 then adjust("zoom",n/100) else vim.notify("Lumen: zoom must be 25..800 percent",vim.log.levels.WARN) end
  end,{nargs=1,force=true})
  vim.api.nvim_create_user_command("LumenPan",function(a)
    local x,y=a.args:match("^([%-%.%d]+)%s+([%-%.%d]+)$")
    if tonumber(x) and tonumber(y) then adjust("pan",{tonumber(x)/100,tonumber(y)/100}) end
  end,{nargs="+",force=true})
  vim.api.nvim_create_user_command("LumenPage",function(a) adjust("page",a.args) end,{nargs=1,force=true})
  vim.api.nvim_create_user_command("LumenPause",function() adjust("pause") end,{force=true})
end
return M
