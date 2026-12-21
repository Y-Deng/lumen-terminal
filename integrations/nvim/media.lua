-- Local preview broker: explicit argv, one cancellable worker, private session cache.
local M = {}
local run, warm, prime = dofile(vim.fs.joinpath(vim.fs.dirname(debug.getinfo(1,"S").source:sub(2)),"worker.lua"))
function M.prime() prime("--image") end
local viewers, cache, order, worker, refresh, closing = {}, {}, {}, nil, nil, false
local visible, next_visible = {}, nil
local MAX_INACTIVE = 8
local MAX_INACTIVE_BYTES = 32 * 1024 * 1024
local epoch = 0
local worker_key, worker_path
local viewer_windows={}
local uv = vim.uv
local project = dofile(vim.fs.joinpath(vim.fs.dirname(debug.getinfo(1, "S").source:sub(2)), "project.lua"))
local revisions, poller = {}, nil
local function revision(path)
  local s=uv.fs_stat(path)
  if not s then return 'missing' end
  return table.concat({s.size,s.mtime.sec,s.mtime.nsec,s.ctime.sec,s.ctime.nsec,s.ino or 0},':')
end
local function changed() if refresh then refresh() end end
function M.supported(path) return path:lower():match("%.(.-)$") and vim.tbl_contains({"png","jpg","jpeg","webp","gif","pdf"}, path:lower():match("%.([^.]*)$")) end
function M.resolve(path, directory, boundary)
  if type(path) ~= "string" or #path > 4096 or path:find("%z") or path:find("://",1,true)
    or path:match("^[/\\][/\\]") or not M.supported(path) then return nil, "Unsupported local preview path" end
  if directory then
    if path:match("^[/\\]") or path:match("^%a:") then return nil, "Use a relative image path" end
    path = vim.fs.joinpath(directory, path)
  end
  local real = uv.fs_realpath(path)
  if not real or real:match("^[/\\][/\\]") then return nil, "Missing local image/PDF" end
  if directory then
    local root = project.canonical(boundary or directory)
    if not root then return nil, "Missing document directory" end
    local value = project.canonical(real)
    if not value or not project.contains(root, value) then return nil, "Image is outside the document project" end
  end
  local stat = uv.fs_stat(real)
  local max = real:lower():match("%.pdf$") and 64 or 32
  if not stat or stat.type ~= "file" or stat.size <= 0 or stat.size > max*1024*1024 then return nil, "File limit: " .. max .. " MiB" end
  return real
end
local function unlink(entry)
  if entry and entry.result and vim.env.LUMEN_MEDIA_DIR then
    local id = entry.result.id
    if id and id:match("^asset%-%w+%.lmp$") then return uv.fs_unlink(vim.fs.joinpath(vim.env.LUMEN_MEDIA_DIR,id)) end
  end
end
local function cache_key(path, page)
  return path .. "\0" .. (page or 1)
end
local function keep(key)
  if next_visible then next_visible[key] = true end
end
local function trim(required)
  local inactive, bytes, freed = 0, 0, 0
  for _,key in ipairs(order) do
    if not visible[key] then inactive = inactive + 1; bytes = bytes + (cache[key].bytes or 0) end
  end
  local index = 1
  while inactive > 0 and (inactive > MAX_INACTIVE or bytes > MAX_INACTIVE_BYTES or freed < (required or 0)) do
    local key = order[index]
    if visible[key] then index = index + 1
    else
      table.remove(order, index)
      local entry = cache[key]
      for _,v in pairs(viewers) do
        if entry.result and entry.result == v.display then
          v.display=nil; v.display_page=nil
        end
      end
      if unlink(entry) then freed = freed + entry.bytes end
      cache[key] = nil
      inactive = inactive - 1
      bytes = bytes - (entry.bytes or 0)
    end
  end
  return freed
end
M.reclaim = trim
function M.begin_view()
  next_visible = {}
end
function M.finish_view(committed)
  if committed then
    visible = next_visible
    for i=#order,1,-1 do
      local key = order[i]
      if not visible[key] and cache[key].quota then
        cache[key] = nil
        table.remove(order,i)
      end
    end
    trim()
  end
  next_visible = nil
end
local function invalidate(real)
  if worker and worker_path==real then
    epoch=epoch+1;worker:kill(9);worker=nil;worker_key=nil;worker_path=nil
  end
  for key,entry in pairs(cache) do
    if key:sub(1,#real+1)==real..'\0' then unlink(entry);cache[key]=nil end
  end
  for n=#order,1,-1 do if not cache[order[n]] then table.remove(order,n) end end
  for _,v in pairs(viewers) do if v.path==real then
    v.display=nil;v.display_page=nil;v.pages=nil;v.info=nil
  end end
end
local function check_revision(real)
  local now=revision(real)
  local stale=revisions[real] and revisions[real]~=now
  revisions[real]=now
  if stale then invalidate(real) end
  return stale
end
function M.check_files()
  local paths={}
  for _,win in ipairs(vim.api.nvim_tabpage_list_wins(0)) do
    local v=viewers[vim.api.nvim_win_get_buf(win)]
    if v then paths[v.path]=true end
  end
  for key in pairs(cache) do paths[key:match('^(.-)%z')]=true end
  for path in pairs(revisions) do if not paths[path] then revisions[path]=nil end end
  local stale=false
  for path in pairs(paths) do if check_revision(path) then stale=true end end
  if stale then changed() end
end
local function label(v, message)
  local pages=v.pages or "?"
  local keys=v.pdf and "n/p PgDn/PgUp:page  gp:jump  +/-:zoom  0:fit  q:close" or "+/-:zoom  hjkl/wheel:pan  0:fit  P:pause  q:close"
  return "Page "..v.page.."/"..pages.." | "..math.floor(v.zoom*100).."% | "..(message or keys)
end
local function set_status(buf,v,message)
  local text=label(v,message)
  if v.status~=text then
    v.status=text;local readonly=vim.bo[buf].readonly;vim.bo[buf].readonly=false;vim.bo[buf].modifiable=true
    vim.api.nvim_buf_set_lines(buf,1,2,false,{text})
    vim.bo[buf].modified=false;vim.bo[buf].modifiable=false;vim.bo[buf].readonly=readonly
  end
end
local function status(real, page, entry)
  for buf,v in pairs(viewers) do
    if vim.api.nvim_buf_is_valid(buf) and v.path == real and v.page == page then
      local info=entry.result and entry.result.info
      if info then v.info=info;v.pages=info.pages;v.display=entry.result;v.display_page=page end
      set_status(buf,v,entry.error or (not info and ("Loading..."..(v.display_page and " showing page "..v.display_page or "")) or nil))
    end
  end
end
function M.load(path, directory, page, retried, cached_only)
  local real, err = M.resolve(path, directory)
  if not real then return nil, err end
  check_revision(real)
  local key = cache_key(real, page)
  keep(key)
  if cache[key] then
    for i, old in ipairs(order) do
      if old == key then table.remove(order, i); order[#order+1] = key; break end
    end
    status(real,page or 1,cache[key]); return cache[key].result, cache[key].error
  end
  if worker or (cached_only and (not warm() or real:lower():match("%.pdf$"))) then
    status(real,page or 1,{});return nil, "Loading preview..."
  end
  local cache_root = vim.env.LUMEN_MEDIA_DIR
  if not cache_root then status(real,page or 1,{error="Run Neovim inside Lumen Iced"}); return nil, "Run Neovim inside Lumen Iced" end
  local helper = vim.fs.joinpath(vim.env.LUMEN_HOME or "", "bin", "lumen-media" .. (vim.fn.has("win32") == 1 and ".exe" or ""))
  if vim.fn.executable(helper) == 0 then status(real,page or 1,{error="Missing bundled lumen-media; extract the full package"}); return nil, "Missing bundled lumen-media; extract the full package" end
  local entry = {}; cache[key] = entry
  status(real,page or 1,entry)
  worker_key=key;worker_path=real
  local request_epoch = epoch
  worker = run({helper, real, tostring(page or 1)}, {text=true, timeout=21000}, function(result)
    vim.schedule(function()
      if request_epoch == epoch then worker = nil;worker_key=nil;worker_path=nil end
      local ok, decoded = pcall(vim.json.decode, result.stdout or "")
      if ok and decoded and decoded.id and decoded.id:match("^asset%-%w+%.lmp$") and decoded.info and result.code == 0 then
        entry.result = decoded
        entry.bytes = decoded.bytes or (uv.fs_stat(vim.fs.joinpath(cache_root, decoded.id)) or {}).size or 0
      else entry.error = ok and decoded and decoded.error or "Preview decoder failed or timed out" end
      if closing or request_epoch ~= epoch then unlink(entry); return end
      if check_revision(real) then unlink(entry);changed();return end
      if ok and decoded and decoded.cache_deficit then
        if not retried and visible[key] then
          local needed = decoded.cache_deficit
          local freed = trim(needed)
          if freed < needed and M.reclaim_math then freed = freed + M.reclaim_math(needed-freed) end
          if freed > 0 then
            cache[key] = nil
            M.load(real, nil, page, true)
            return
          end
        end
        entry.quota = true
        entry.error = "预览缓存空间不足，可用 :LumenCache 调整"
      end
      order[#order+1] = key
      status(real,page or 1,entry)
      trim()
      changed()
    end)
  end)
  return nil, "Loading preview..."
end
function M.viewer(buf) return viewers[buf] end
-- A reverse gesture can reuse a decoded asset without resolving its file
-- again. Only serve a live cache hit; the settled update revalidates it.
function M.revisit(real,page)
  local key=cache_key(real,page)
  local entry=cache[key]
  if not entry or not entry.result then return end
  keep(key)
  return entry.result
end
function M.display(buf)
  local v = viewers[buf]
  if v and v.display then
    keep(cache_key(v.path, v.display_page))
    return v.display
  end
end
function M.block(buf)
  local v = viewers[buf]
  if v then return {kind="image",first=3,last=3,path=v.path,direct=true,page=v.page} end
end
local function adjust(what, value)
  local buf=vim.api.nvim_get_current_buf()
  local v = viewers[buf]
  if what == "zoom" then
    if v then v.zoom=math.max(0.25,math.min(8,value)); v.x=0;v.y=0
    else vim.b.lumen_image_zoom=math.max(0.25,math.min(4,value)) end
  elseif v and what == "pan" then v.x=math.max(0,math.min(1,v.x+value[1]));v.y=math.max(0,math.min(1,v.y+value[2]))
  elseif v and what == "pause" then v.paused=not v.paused
  elseif v and what == "page" then
    local target=value == "next" and v.page+vim.v.count1 or (value == "prev" and v.page-vim.v.count1 or tonumber(value))
    if target and target%1==0 and target>=1 and target<=1000000 and (not v.pages or target<=v.pages) then
      if target~=v.page then
        v.page=target;v.x=0;v.y=0
        -- Rapid paging keeps only the latest request; stale completion cannot replace it.
        if worker and worker_path==v.path then
          epoch=epoch+1;worker:kill(9);worker=nil
          if worker_key and cache[worker_key] and not cache[worker_key].result then cache[worker_key]=nil end
          worker_key=nil;worker_path=nil
        end
        set_status(buf,v,"Loading..."..(v.display_page and " showing page "..v.display_page or ""))
      end
    else vim.notify("Lumen: PDF page is out of range",vim.log.levels.WARN) end
  end
  if v and what~="page" then set_status(buf,v) end
  changed()
end
local function navigate(delta)
  local v=viewers[vim.api.nvim_get_current_buf()]
  if v and v.pdf and (v.zoom<=1 or (delta>0 and v.y>=1) or (delta<0 and v.y<=0)) then
    local target=v.page+(delta>0 and vim.v.count1 or -vim.v.count1)
    if target>=1 and (not v.pages or target<=v.pages) then adjust("page",target) end
  else adjust("pan",{0,delta*vim.v.count1}) end
end
function M.install(callback)
  refresh=callback
  local group=vim.api.nvim_create_augroup("LumenLocalImages",{clear=true})
  if poller then poller:stop();poller:close() end
  poller=uv.new_timer()
  poller:start(250,250,vim.schedule_wrap(function() if not closing then M.check_files() end end))
  vim.api.nvim_create_autocmd({'FocusGained','BufEnter'},{group=group,callback=M.check_files})
  vim.api.nvim_create_autocmd("BufReadCmd",{group=group,pattern={"*.[pP][nN][gG]","*.[jJ][pP][gG]","*.[jJ][pP][eE][gG]","*.[wW][eE][bB][pP]","*.[gG][iI][fF]","*.[pP][dD][fF]"},callback=function(args)
    local path=vim.api.nvim_buf_get_name(args.buf)
    local real,err=M.resolve(path)
    viewers[args.buf]={path=real or path,page=1,zoom=1,x=0,y=0,paused=false,pdf=path:lower():match("%.pdf$")~=nil}
    vim.bo[args.buf].modifiable=true
    vim.api.nvim_buf_set_lines(args.buf,0,-1,false,{"Lumen preview: " .. vim.fn.fnamemodify(path,":t"),err or "Loading preview...","[native preview]"})
    vim.bo[args.buf].buftype="nofile";vim.bo[args.buf].bufhidden="hide";vim.bo[args.buf].swapfile=false
    vim.bo[args.buf].filetype="lumenimage";vim.bo[args.buf].modified=false;vim.bo[args.buf].modifiable=false;vim.bo[args.buf].readonly=true
    local map=function(key,fn) vim.keymap.set("n",key,fn,{buffer=args.buf,silent=true,nowait=true}) end
    map("+",function() adjust("zoom",viewers[args.buf].zoom*1.25) end)
    map("-",function() adjust("zoom",viewers[args.buf].zoom/1.25) end)
    map("0",function() adjust("zoom",1) end)
    for key,delta in pairs({h={-0.1,0},l={0.1,0},["<Left>"]={-0.1,0},["<Right>"]={0.1,0}}) do map(key,function() adjust("pan",delta) end) end
    for key,delta in pairs({j=0.1,k=-0.1,["<Down>"]=0.1,["<Up>"]=-0.1,["<ScrollWheelDown>"]=0.1,["<ScrollWheelUp>"]=-0.1}) do map(key,function() navigate(delta) end) end
    -- Space remains the leader in every viewer, including PNG and GIF.
    if not viewers[args.buf].pdf then map("P",function() adjust("pause") end) end
    map("]",function() adjust("page","next") end);map("[",function() adjust("page","prev") end)
    if viewers[args.buf].pdf then
      for _,key in ipairs({"n","<PageDown>","<C-f>"}) do map(key,function() adjust("page","next") end) end
      for _,key in ipairs({"p","b","<PageUp>","<C-b>"}) do map(key,function() adjust("page","prev") end) end
      map("gg",function() adjust("page",1) end)
      map("G",function() adjust("page",vim.v.count>0 and vim.v.count or viewers[args.buf].pages) end)
      map("gp",function()
        local buf=args.buf
        vim.ui.input({prompt="PDF page: "},function(value)
          if value and vim.api.nvim_get_current_buf()==buf then adjust("page",value) end
        end)
      end)
    end
    map("q",function()
      -- Close the preview buffer, preserving the editor and its current split.
      local previous=vim.fn.bufnr('#')
      if previous>0 and previous~=args.buf and vim.api.nvim_buf_is_valid(previous) then
        vim.api.nvim_set_current_buf(previous)
      else vim.cmd('enew') end
      vim.api.nvim_buf_delete(args.buf,{force=true})
      changed()
    end)
    changed()
  end})
  vim.api.nvim_create_autocmd("BufWinEnter",{group=group,callback=function(a)
    local win=vim.api.nvim_get_current_win()
    if viewers[a.buf] then
      if not viewer_windows[win] then
        viewer_windows[win]={}
        for _,key in ipairs({'wrap','number','relativenumber','signcolumn','scrolloff'}) do viewer_windows[win][key]=vim.wo[win][key] end
      end
      vim.wo.wrap=false;vim.wo.number=false;vim.wo.relativenumber=false;vim.wo.signcolumn="no";vim.wo.scrolloff=0
    end
  end})
  vim.api.nvim_create_autocmd("BufWinLeave",{group=group,callback=function(a)
    local win=vim.api.nvim_get_current_win();local saved=viewer_windows[win]
    if viewers[a.buf] and saved then for key,value in pairs(saved) do vim.wo[win][key]=value end;viewer_windows[win]=nil end
  end})
  vim.api.nvim_create_autocmd("BufWipeout",{group=group,callback=function(a) viewers[a.buf]=nil end})
  vim.api.nvim_create_autocmd("VimLeavePre",{group=group,callback=function()
    if poller then poller:stop();poller:close();poller=nil end
    closing=true;if worker then worker:kill(9) end
    for _,entry in pairs(cache) do unlink(entry) end
  end})
end
function M.reset()
  epoch=epoch+1
  if worker then worker:kill(9); worker=nil end
  worker_key=nil;worker_path=nil
  for _,v in pairs(viewers) do v.display=nil;v.display_page=nil end
  for _,entry in pairs(cache) do unlink(entry) end
  cache={};order={};revisions={};visible={};changed()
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
