-- One serial decoder per editor queue. Windows process creation may take
-- hundreds of ms. Only the private worker thread waits for CreateProcess.
local uv=vim.uv
local channel
local active={}
local leaving=false
-- A Rune bundle provides both helpers. Iced provides only lumen-media.
-- Use the same decision for UI features and worker selection, including
-- when the host executable lives outside the runtime (macOS .app).
local function vector_helper()
  local home=vim.env.LUMEN_HOME
  if not home or home=="" or vim.env.LUMEN_RASTER_ONLY then return end
  local suffix=vim.fn.has("win32")==1 and ".exe" or ""
  local preview=vim.fs.joinpath(home,"bin","lumen-preview"..suffix)
  if vim.fn.executable(preview)==1
      and vim.fn.executable(vim.fs.joinpath(home,"bin","lumen-media"..suffix))==1 then
    return preview
  end
end

-- Runs in a separate Lua state. Own the child handle here until exit so
-- cancellation never targets a recycled PID. Control EOF means stop.
local function serve(path,mode,input,output,cancel,owner,done)
  local u=require("luv")
  local ctl=u.new_pipe()
  assert(ctl:open(cancel))
  local env={}
  for k,v in pairs(u.os_environ()) do
    if k~="LUMEN_MATH_OWNER" then env[#env+1]=k.."="..v end
  end
  if owner~="" then env[#env+1]="LUMEN_MATH_OWNER="..owner end
  local proc,pid
  proc,pid=u.spawn(path,{args={mode},stdio={input,output,nil},env=env,hide=true},function()
    proc:close()
    if not ctl:is_closing() then ctl:close() end
  end)
  u.fs_close(input)
  if proc then
    -- The parent does not write any requests until it receives this line.
    u.fs_write(output,tostring(pid).."\n",-1)
    ctl:read_start(function()
      if not ctl:is_closing() then ctl:close() end
      if not proc:is_closing() then proc:kill(9) end
    end)
  else
    ctl:close()
  end
  u.fs_close(output)
  u.run()
  done:send()
end

local function finish(c,result)
  local cb=c.pending
  c.pending,c.request=nil,nil
  if cb then cb(result) end
end
local function close(c)
  if channel==c then channel=nil end
  for _,pipe in ipairs(c.handles) do
    if not pipe:is_closing() then pipe:close() end
  end
  c.closed=true
  finish(c,{code=1})
end
local function reap(c)
  if not active[c] then return end
  active[c]=nil
  c.thread:join()
  c.done:close()
  close(c)
end
local function flush(c)
  if c.closed or not c.pid or not c.request then return end
  local data=c.request
  c.request=nil
  if not c.writer:write(data,function(err) if err then close(c) end end) then close(c) end
end
local function receive(c,err,chunk)
  if c.closed then return end
  if err or not chunk then close(c);return end
  c.output=c.output..chunk
  if #c.output>1024*1024 then close(c);return end
  if c.output:sub(-1)~="\n" then return end
  local line=c.output
  c.output=""
  if not c.pid then
    c.pid=tonumber(line)
    if not c.pid then close(c);return end
    flush(c)
    vim.schedule(function()
      if not leaving then
        vim.api.nvim_exec_autocmds("User",{pattern="LumenPreviewReady",data={pid=c.pid,mode=c.mode}})
      end
    end)
  elseif c.pending then
    finish(c,{code=0,stdout=line})
  end
end

local function launch(path,mode,owner)
  local c={output="",handles={},mode=mode}
  local fds={}
  local function pair(write)
    local p=assert(uv.pipe({nonblock=not write},{nonblock=write}))
    local parent,child=p.read,p.write
    if write then parent,child=child,parent end
    fds[#fds+1]=child
    local pipe=assert(uv.new_pipe())
    c.handles[#c.handles+1]=pipe
    if not pipe:open(parent) then uv.fs_close(parent);error("preview pipe") end
    return pipe
  end
  local ok=pcall(function()
    c.writer=pair(true)
    local reader=pair(false)
    pair(true) -- Keep the control pipe open until close().
    c.done=assert(uv.new_async(function() reap(c) end))
    assert(reader:read_start(function(err,chunk) receive(c,err,chunk) end))
    c.thread=assert(uv.new_thread(serve,path,mode,fds[1],fds[2],fds[3],owner,c.done))
  end)
  if not ok then
    for _,fd in ipairs(fds) do uv.fs_close(fd) end
    if c.done then c.done:close() end
    close(c)
    return
  end
  active[c]=true
  channel=c
  return c
end

vim.api.nvim_create_autocmd("VimLeavePre",{once=true,callback=function()
  leaving=true
  for c in pairs(active) do close(c) end
  for c in pairs(active) do reap(c) end
end})

local function warm() return channel~=nil end
local function prime(mode,owner)
  if channel or leaving or not vim.env.LUMEN_MEDIA_DIR or not vim.env.LUMEN_HOME then return channel end
  local path=vector_helper()
  if path then return launch(path,mode,owner or "") end
end
local function run(argv,opts,callback)
  -- Standalone PDF rendering remains in its own disposable process.
  if not opts.stdin and argv[2]:lower():match("%.pdf$") then return vim.system(argv,opts,callback) end
  local c=prime(opts.stdin and "--math" or "--image",opts.env and opts.env.LUMEN_MATH_OWNER)
  if not c then return vim.system(argv,opts,callback) end
  assert(not c.pending,"Concurrent requests on a serial preview queue")
  c.pending=callback
  c.request=(opts.stdin or vim.json.encode({argv[2],tonumber(argv[3])})).."\n"
  flush(c)
  return {
    kill=function() if c.pending==callback then close(c) end end,
    wait=function(_,ms)
      if c.closed and active[c] and not leaving then
        vim.wait(ms,function() return not active[c] end,5)
      end
    end,
  }
end
return run,warm,prime,vector_helper
