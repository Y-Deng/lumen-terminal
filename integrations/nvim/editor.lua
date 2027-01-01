-- A single editor endpoint for local Lumen panes. Keep the v1 Lcode wire names
-- for existing clients. The same endpoint serves independently installed tools.
local M = {}
local uv = vim.uv
local owner, navigation, legacy
local MAX_BYTES = 64 * 1024
local here = vim.fs.dirname(debug.getinfo(1,'S').source:sub(2))
local project = dofile(vim.fs.joinpath(here, 'project.lua'))
local canonical=project.canonical
local function read_json(path, max)
  local info = uv.fs_lstat(path)
  if not info or info.type ~= "file" or info.size > (max or 4096) then return nil end
  local fd = uv.fs_open(path, "r", 0)
  if not fd then return nil end
  local data = uv.fs_read(fd, info.size, 0); uv.fs_close(fd)
  local ok, value = pcall(vim.json.decode, data or "")
  return ok and type(value) == "table" and value or nil
end
local function position(buf, value)
  local line = vim.api.nvim_buf_get_lines(buf, value[2] - 1, value[2], false)[1] or ""
  local col = math.min(math.max(value[3], 1), #line + 1)
  -- getregionpos returns the last byte of the ending character, not its first.
  local character = col > #line and vim.fn.strchars(line) or vim.fn.charidx(line, col - 1, true)
  return { line = value[2], byteColumn = col, column = character + 1, offset = value[4] or 0 }
end
function M.capture(mode, first, last)
  local buf = vim.api.nvim_get_current_buf()
  local file = vim.api.nvim_buf_get_name(buf)
  if file == "" or vim.bo[buf].buftype ~= "" then error("请先打开一个有文件名的普通文本缓冲区") end
  local kind = mode or vim.fn.mode()
  if kind ~= "v" and kind ~= "V" and kind ~= "\22" then
    kind = "V"; first = vim.fn.getpos("."); last = first
  end
  first = first or vim.fn.getpos("v"); last = last or vim.fn.getpos(".")
  local options = { type = kind, exclusive = vim.o.selection == "exclusive" }
  local left, right = math.min(first[2], last[2]), math.max(first[2], last[2])
  if right - left >= (kind == "\22" and 1024 or MAX_BYTES)
      or (kind ~= "\22" and right - left > 1 and
          vim.api.nvim_buf_get_offset(buf, right-1) - vim.api.nvim_buf_get_offset(buf, left) > MAX_BYTES) then
    error("选区过大，请缩小选区")
  end
  local lines = vim.fn.getregion(first, last, options)
  local points = vim.fn.getregionpos(first, last, options)
  local ranges = {}
  if #points == 0 then error("没有可发送的选区") end
  if kind == "\22" then
    for i, pair in ipairs(points) do ranges[#ranges + 1] = { start = position(buf, pair[1]), ["end"] = position(buf, pair[2]), text = lines[i] } end
  else
    ranges[1] = { start = position(buf, points[1][1]), ["end"] = position(buf, points[#points][2]), text = table.concat(lines, "\n") }
  end
  if #table.concat(lines, "\n") > MAX_BYTES then error("选区超过 64 KiB，请缩小选区") end
  local cwd = canonical(vim.fn.getcwd())
  if not cwd then error("当前工作目录不存在") end
  return { v = 1, cwd = cwd, file = vim.fs.normalize(file), filetype = vim.bo[buf].filetype,
    modified = vim.bo[buf].modified, selection = kind == "v" and "character" or kind == "V" and "line" or "block", ranges = ranges }
end
local function live_receiver(root,value)
  if not value or value.v~=1 or type(value.id)~="string" or #value.id~=32
    or not value.id:match("^[a-f0-9]+$") or (value.inbox~="draft-"..value.id and value.inbox~="lcode-editor-"..value.id)
    or type(value.pid)~="number" or value.pid<=0 or value.pid%1~=0
    or type(value.updatedAt)~="number" or math.abs(os.time()*1000-value.updatedAt)>=10000 then return end
  local ok,alive,err=pcall(uv.kill,value.pid,0)
  -- EPERM does not imply that the process has exited.
  if not ok or (not alive and not (type(err)=="string" and err:match("^EPERM:"))) then return end
  local inbox=vim.fs.joinpath(root,value.inbox)
  local info=uv.fs_lstat(inbox)
  if info and info.type=="directory" then return inbox end
end
function M.targets(cwd, media)
  media = media or vim.env.LUMEN_MEDIA_DIR
  if not media then return {} end
  local parent = vim.fs.dirname(media)
  local scan = uv.fs_scandir(parent)
  if not scan then return {} end
  local found, count = {}, 0
  local root_project,scope=project.root(cwd),vim.env.LUMEN_EDITOR_SCOPE
  while count < 4096 do
    local name, kind = uv.fs_scandir_next(scan)
    if not name then break end
    if kind == "directory" and name:match("^lumen%-preview%-") then
      -- The OS temp directory can contain tens of thousands of unrelated files.
      -- Bound candidate inspection, not entries before the first Lumen directory.
      count = count + 1
      local root = vim.fs.joinpath(parent, name)
      local value = read_json(vim.fs.joinpath(root, "draft.json")) or read_json(vim.fs.joinpath(root, "lcode-editor.json"))
      if value and type(value.title) == "string"
        and (not scope or scope == value.scope)
        and (not value.editor or value.editor == owner)
        and (value.cwd == cwd or (root_project and value.project == root_project)) then
        value.path = live_receiver(root, value)
        if value.path then found[#found + 1] = value end
      end
    end
  end
  table.sort(found, function(a, b) return a.pid < b.pid or (a.pid == b.pid and a.id < b.id) end)
  return found
end
function M.deliver(context, target, callback)
  callback = callback or function(ok, err)
    vim.notify(ok and "已交给目标工具，未自动提交" or ("Lumen: " .. tostring(err)), ok and vim.log.levels.INFO or vim.log.levels.WARN)
  end
  if not target.ready then callback(false, "目标暂时无法接收选区，请先关闭弹窗并切回输入模式"); return end
  local value = vim.deepcopy(context)
  if target.plugin then
    local root = project.root(context.cwd)
    local real = project.canonical(context.file)
    if not real and not uv.fs_lstat(context.file) then real = project.canonical(vim.fs.dirname(context.file)) end
    if not owner or not root or not real or not project.contains(root, real) then
      callback(false, "当前文件不在目标工具的工程内")
      return
    end
    value.sender = owner
  end
  value.id = vim.fn.sha256(tostring(uv.hrtime()) .. ":" .. vim.fn.getpid() .. ":" .. target.id):sub(1, 32)
  value.target = target.id; value.createdAt = os.time() * 1000
  local bytes = vim.json.encode(value)
  if #bytes > 256 * 1024 then callback(false, "选区信息过大，请缩小选区"); return end
  local file = vim.fs.joinpath(target.path, value.id .. ".json")
  local temp = file .. ".tmp"
  local fd, err = uv.fs_open(temp, "wx", 384)
  if not fd then callback(false, err); return end
  local written, write_error = uv.fs_write(fd, bytes, 0); uv.fs_close(fd)
  if written ~= #bytes then uv.fs_unlink(temp); callback(false, write_error or "选区写入不完整"); return end
  local renamed, rename_error = uv.fs_rename(temp, file)
  if not renamed then uv.fs_unlink(temp); callback(false, rename_error); return end
  local deadline = uv.hrtime() + 5e9
  local ack_file = vim.fs.joinpath(target.path, value.id .. ".ack.json")
  local function poll()
    local ack = read_json(ack_file)
    if ack and ack.id == value.id then
      uv.fs_unlink(ack_file); callback(ack.ok == true, ack.error); return
    end
    if uv.hrtime() >= deadline then
      uv.fs_unlink(file)
      callback(false, "确认超时，请检查目标工具。未自动重试或提交。")
      return
    end
    vim.defer_fn(poll, 100)
  end
  vim.defer_fn(poll, 100)
end
function M.send(mode, first, last)
  local ok, context = pcall(M.capture, mode, first, last)
  if not ok then vim.notify(tostring(context), vim.log.levels.WARN); return end
  local targets = M.targets(context.cwd)
  if #targets == 0 then vim.notify("当前工程没有可用的接收端。请在同一工程打开支持选区的工具。", vim.log.levels.WARN); return end
  if #targets == 1 then M.deliver(context, targets[1]); return end
  vim.ui.select(targets, { prompt = "将选区发送到哪个工具？", format_item = function(t)
    return string.format("%s  [PID %d]%s", t.title, t.pid, t.ready and "" or "（输入暂不可用）")
  end }, function(target) if target then M.deliver(context, target) end end)
end

local function publish(path,value)
  local temp=path..'.'..tostring(uv.hrtime())..'.tmp'
  local bytes=vim.json.encode(value)
  if #bytes > 256*1024 then return false end
  local fd=uv.fs_open(temp,'wx',384)
  if not fd then return false end
  local written=uv.fs_write(fd,bytes,0);uv.fs_close(fd)
  if written==#bytes and uv.fs_rename(temp,path) then return true end
  uv.fs_unlink(temp)
  return false
end

local function notify_window(data)
  if not navigation and not legacy then error("编辑器导航授权失效") end
  if navigation then data.navToken=navigation end
  vim.api.nvim_ui_send('\27]777;lumen;'..vim.json.encode(data)..'\7')
end

local function token(value)
  return type(value)=='string' and #value==32 and value:match('^[a-f0-9]+$')~=nil
end

function M.open_location(file,line,column)
  local real=canonical(file)
  local stat=real and uv.fs_stat(real)
  if not stat or stat.type~='file' then error('找不到引用的本地文件') end
  local buf, win
  for _,candidate in ipairs(vim.api.nvim_list_bufs()) do
    if canonical(vim.api.nvim_buf_get_name(candidate))==real then buf=candidate;break end
  end
  buf=buf or vim.fn.bufadd(file)
  vim.fn.bufload(buf)
  if vim.bo[buf].buftype~='' then error('此引用没有可跳转的文本缓冲区') end
  if line>vim.api.nvim_buf_line_count(buf) then error('引用行号超过当前文件长度') end
  local current=vim.api.nvim_get_current_win()
  local function editing_window(candidate)
    return vim.api.nvim_win_get_config(candidate).relative==''
      and vim.bo[vim.api.nvim_win_get_buf(candidate)].buftype==''
  end
  for _,candidate in ipairs(vim.api.nvim_list_wins()) do
    if editing_window(candidate) and vim.api.nvim_win_get_buf(candidate)==buf then
      win=candidate
      if candidate==current then break end
    end
  end
  if not win then
    win=editing_window(current) and current or nil
    for _,candidate in ipairs(vim.api.nvim_tabpage_list_wins(0)) do
      if not win and editing_window(candidate) then win=candidate end
    end
  end
  if not win then vim.cmd('split');win=vim.api.nvim_get_current_win() end
  local mode=vim.fn.mode()
  if mode=='v' or mode=='V' or mode=='\22' then vim.cmd.normal({args={'\27'},bang=true}) end
  vim.api.nvim_set_current_win(win)
  if vim.api.nvim_win_get_buf(win)~=buf then vim.api.nvim_win_set_buf(win,buf) end
  local text=vim.api.nvim_buf_get_lines(buf,line-1,line,false)[1] or ''
  local byte=vim.fn.byteidxcomp(text,(column or 1)-1)
  vim.api.nvim_win_set_cursor(win,{line,byte<0 and #text or byte})
  vim.cmd('normal! zv')
end

-- A disposable, unsaved buffer. Never interpret a path, a modeline or the
-- supplied text as an editor command.
function M.scratch(lines, filetype)
  local buf=vim.api.nvim_create_buf(false,true)
  vim.bo[buf].modeline=false
  vim.bo[buf].bufhidden='wipe'
  vim.api.nvim_buf_set_lines(buf,0,-1,false,lines)
  vim.api.nvim_open_win(buf,true,{split='below',win=0})
  vim.bo[buf].filetype=filetype
end

local function receive_jumps()
  local media,scope=vim.env.LUMEN_MEDIA_DIR,vim.env.LUMEN_EDITOR_SCOPE
  if not media or not scope then return end
  media=uv.fs_realpath(media)
  if not media then return end
  -- A missing or malformed token in a modern pane must never enable legacy
  -- object writes. Historical Iced packages did not have the marker at all.
  local marker,_,code=uv.fs_lstat(vim.fs.joinpath(media,'.navigation'))
  legacy=navigation==nil and not marker and code=='ENOENT'
  if not token(navigation) then navigation=nil end
  owner=vim.fn.sha256(tostring(uv.hrtime())..':'..vim.fn.getpid()):sub(1,32)
  local inbox_name='nvim-editor-'..owner
  local inbox=vim.fs.joinpath(media,inbox_name)
  if not uv.fs_mkdir(inbox,448) then return end
  -- Keep a single inbox and watcher. Legacy clients still discover it under the v1 descriptor.
  local descriptor=vim.fs.joinpath(media,'editor.json')
  local previous=vim.fs.joinpath(media,'nvim-editor.json')
  local function announce()
    local cwd=canonical(vim.fn.getcwd())
    if not cwd then return end
    local root=project.root(cwd)
    local file=vim.bo.buftype=="" and canonical(vim.api.nvim_buf_get_name(0))
    local endpoint={v=1,scope=scope,pid=vim.fn.getpid(),id=owner,inbox=inbox_name,
      cwd=cwd,project=root,file=root and file and project.contains(root,file) and file or ""}
    publish(descriptor,endpoint)
    publish(previous,endpoint)
  end
  local api=dofile(vim.fs.joinpath(here,'plugin_api.lua'))(M,project,read_json,publish,media,inbox,scope)
  local closed=false
  -- Responses may outlive a crashing client. Bound both outstanding responses
  -- and timer count. Claimed responses are forgotten on the next sweep.
  local replies,reap_pending={},false
  local function reap()
    if closed then return end
    local now=uv.hrtime()
    for file,expires in pairs(replies) do
      if now>expires then uv.fs_unlink(file); replies[file]=nil
      elseif not uv.fs_lstat(file) then replies[file]=nil end
    end
    reap_pending=next(replies)~=nil
    if reap_pending then vim.defer_fn(reap, 3000) end
  end
  local function handle(file,id)
    local request=read_json(file,256*1024)
    if not request then return end
    if vim.tbl_count(replies)>=64 then
      for path in pairs(replies) do
        if not uv.fs_lstat(path) then replies[path]=nil end
      end
      if vim.tbl_count(replies)>=64 then return end
    end
    local ok,result=pcall(function()
      if request.v~=1 or request.id~=id or request.target~=owner or not token(id)
        or type(request.createdAt)~='number' or math.abs(os.time()*1000-request.createdAt)>12000
        then error('请求已失效') end
      if request.method~=nil or request.plugin~=nil or request.session~=nil then
        if request.method == "jump" and not navigation then error("编辑器导航授权失效") end
        local result = api.call(request)
        if request.method == "jump" then
          notify_window({control="editor-navigation",event="jumped",origin=request.origin,ticket=id})
        end
        return result
      end
      if request.selection=='object' then
        if not legacy then error('请使用已授权的编辑器接口') end
        if type(request.source)~='string' or #request.source>65536 or request.source:find('%z')
          or request.cwd~=canonical(vim.fn.getcwd()) or vim.api.nvim_get_mode().mode~='n' then error('请回到 Neovim 普通模式重新选择') end
        local lines=vim.split(request.source:gsub('\r\n','\n'),'\n',{plain=true})
        if request.action=='register' then
          vim.fn.setreg('l',lines,'v')
        elseif request.action=='scratch' then
          M.scratch(lines,({math='tex',tikz='tex',heading='markdown',paragraph='markdown',plot='csv'})[request.filetype] or 'text')
        else error('未知对象操作') end
        return
      end
      if not navigation and not legacy then error("编辑器导航授权失效") end
      if type(request.origin)~='string' or #request.origin>46 or not request.origin:match('^lumen%-preview%-%w+$')
        or type(request.file)~='string' or #request.file>4096 or request.file:find('%c')
        or type(request.line)~='number' or request.line<1 or request.line%1~=0
        or type(request.column)~='number' or request.column<1 or request.column%1~=0 then
        error('文件定位请求已失效')
      end
      local current=project.root(vim.fn.getcwd())
      local origin=vim.fs.joinpath(vim.fs.dirname(media),request.origin)
      local info=uv.fs_lstat(origin)
      local source=info and info.type=='directory' and read_json(vim.fs.joinpath(origin,'lcode-editor.json'),8192)
      if not current or request.project~=current or not source or source.scope~=scope or source.project~=current
        or source.plugin~=nil or not live_receiver(origin,source) or not project.resolve_file(current,request.file) then
        error('引用文件或窗格不属于当前工程')
      end
      M.open_location(request.file,request.line,request.column)
      notify_window({control='editor-navigation',event='jumped',origin=request.origin,ticket=id})
    end)
    uv.fs_unlink(file)
    local ack=vim.fs.joinpath(inbox,id..'.ack.json')
    if not publish(ack,{id=id,ok=ok,result=ok and result or nil,error=not ok and tostring(result) or nil}) then
      publish(ack,{id=id,ok=false,error='回复超过 256 KiB'})
    end
    if not reap_pending then reap_pending=true;vim.defer_fn(reap, 3000) end
    replies[ack]=uv.hrtime()+15e9
  end
  local watcher=uv.new_fs_event()
  if not watcher then uv.fs_rmdir(inbox);return end
  -- Do not allocate one scheduled editor callback per filesystem notification.
  -- Duplicate notifications are common on Windows. Backpressure is a timeout,
  -- never an implicit retry of a request that may already have changed state.
  local queue, queued = {}, {}
  local function drain()
    if closed then return end
    for _=1,math.min(4,#queue) do
      local id=table.remove(queue,1)
      queued[id]=nil
      handle(vim.fs.joinpath(inbox,id..".json"),id)
    end
    if #queue>0 then vim.defer_fn(drain,10) end
  end
  local started=watcher:start(inbox,{},function(err,name)
    if closed or err or not name then return end
    local id=name:match('^([a-f0-9]+)%.json$')
    if not token(id) or queued[id] or #queue>=64 then return end
    queued[id]=true
    queue[#queue+1]=id
    if #queue==1 then vim.schedule(drain) end
  end)
  if not started then watcher:close();uv.fs_rmdir(inbox);return end
  announce()
  vim.api.nvim_create_autocmd({'DirChanged','BufEnter','WinEnter'},{callback=announce})
  vim.api.nvim_create_autocmd('VimLeavePre',{once=true,callback=function()
    closed=true;watcher:stop();watcher:close();api.close()
    for _,path in ipairs({descriptor,previous}) do
      local active=read_json(path)
      if active and active.id==owner then uv.fs_unlink(path) end
    end
    vim.fn.delete(inbox,'rf')
  end})
end

function M.setup(token_from_launcher)
  if vim.env.TERM_PROGRAM ~= "LumenIced" then return end
  navigation=token_from_launcher or vim.env.LUMEN_NAV_TOKEN
  vim.env.LUMEN_NAV_TOKEN=nil
  receive_jumps()
  local function return_to_origin()
    notify_window({control='editor-navigation',event='return'})
  end
  for _, name in ipairs({'LumenReturn','LcodeReturn'}) do
    vim.api.nvim_create_user_command(name,return_to_origin,{desc='Return to the originating pane'})
  end
  if vim.fn.maparg('<leader>cor','n')=='' then
    vim.keymap.set('n','<leader>cor','<cmd>LumenReturn<cr>',{desc='Lumen: return to reply'})
  end
  local function send(args)
    if args.range > 0 then
      local buf = vim.api.nvim_get_current_buf()
      M.send("V", { buf, args.line1, 1, 0 }, { buf, args.line2, 1, 0 })
    else M.send("n") end
  end
  for _, name in ipairs({'LumenSend','LcodeSend'}) do
    vim.api.nvim_create_user_command(name,send,{range=true,desc="Send selection/current line to a project tool"})
  end
  for _, mode in ipairs({ "n", "x" }) do
    if vim.fn.maparg("<leader>coc", mode) == "" then
      vim.keymap.set(mode, "<leader>coc", function() M.send() end, { desc = "Lumen: add context (do not submit)" })
    end
  end
end
M.canonical = canonical
return M
