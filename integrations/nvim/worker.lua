-- One pipe per queue (media or math), scoped to this editor. The callers
-- serialize requests. Never reuse a reply across cancellation or a new child.
local channel
local function finish(c, result)
  local callback=c.pending
  c.pending=nil
  if callback then callback(result) end
end
local function close(c)
  if channel==c then channel=nil end
  if c.proc and not c.proc:is_closing() then pcall(c.proc.kill,c.proc,9) end
end
local function launch(path,mode,env)
  local c={output=""}
  local function read(err,chunk)
    if not chunk or not c.pending then return end
    c.output=c.output..chunk
    if err or #c.output>1024*1024 then
      close(c);finish(c,{code=1});return
    end
    if c.output:sub(-1)=="\n" then
      local response=c.output
      c.output=""
      finish(c,{code=0,stdout=response})
    end
  end
  c.proc=vim.system({path,mode},{stdin=true,env=env,stdout=read,stderr=false},function(result)
    if channel==c then channel=nil end
    finish(c,{code=result.code~=0 and result.code or 1})
  end)
  return c
end

vim.api.nvim_create_autocmd("VimLeavePre",{once=true,callback=function()
  if channel then close(channel) end
end})

local function warm()
  return channel and not channel.proc:is_closing()
end
local function run(argv,opts,callback)
  local path=vim.fs.joinpath(vim.fs.dirname(argv[1]),"lumen-preview.exe")
  -- Other builds and standalone viewers keep their one-shot decoder.
  if vim.fn.has("win32")==0 or vim.fn.executable(path)==0
      or (not opts.stdin and argv[2]:lower():match("%.pdf$")) then
    return vim.system(argv,opts,callback)
  end
  if not warm() then
    local ok,c=pcall(launch,path,opts.stdin and "--math" or "--image",opts.env)
    if not ok then return vim.system(argv,opts,callback) end
    channel=c
  end
  local c=channel
  assert(not c.pending,"Concurrent requests on a serial preview queue")
  c.pending=callback
  local request=opts.stdin or vim.json.encode({argv[2],tonumber(argv[3])})
  local ok=pcall(c.proc.write,c.proc,request.."\n")
  if not ok then close(c);finish(c,{code=1}) end
  return {
    kill=function()
      if c.pending==callback then close(c);finish(c,{code=1}) end
    end,
    wait=function(_,ms)
      if channel~=c then c.proc:wait(ms) end
    end,
  }
end
return run,warm
