-- A read request belongs to one PTY. Never export a buffer on a cursor
-- movement, never reopen its on-disk path, and never invoke a shell.
local uv,api=vim.uv,vim.api
local function snapshot(media,buffers)
  local buf=api.nvim_get_current_buf()
  local title=vim.fn.fnamemodify(api.nvim_buf_get_name(buf),":t")
  if title=="" then title="未命名缓冲区" end
  if vim.bo[buf].modified then title=title.."  •  未保存" end
  local view=media.viewer(buf)
  if view then
    if not view.display or view.display_page~=view.page then
      return {title=title,text="当前页面正在加载，请稍后重新打开阅读模式。"}
    end
    return {title=title.."  ·  "..view.page.." / "..view.pages,format="media",
      images={current=view.display.id}}
  end
  if vim.bo[buf].buftype~="" or vim.bo[buf].binary then return {screen=true} end
  if api.nvim_buf_get_offset(buf,api.nvim_buf_line_count(buf))>1024*1024 then
    return {title=title,text="文档超过 1 MiB 的阅读快照上限，请返回编辑器阅读。"}
  end
  local ft=vim.bo[buf].filetype
  local text=table.concat(api.nvim_buf_get_lines(buf,0,-1,false),"\n")
  if text:find("%z") then return {screen=true} end
  local result={title=title,format=ft,text=text,line=api.nvim_win_get_cursor(0)[1]}
  if buffers[buf] then result.images=buffers[buf].reader_images end
  return result
end

return function(media,buffers)
  local helper=vim.fn.has("win32")==1 and "lumen-preview.exe" or "lumen-preview"
  if not vim.env.LUMEN_MEDIA_DIR or not vim.env.LUMEN_HOME
    or vim.fn.executable(vim.fs.joinpath(vim.env.LUMEN_HOME,"bin",helper))~=1 then return end
  local dir=vim.fs.joinpath(vim.env.LUMEN_MEDIA_DIR,"rune-reader")
  if not uv.fs_mkdir(dir,448) then return end
  local watch=uv.new_fs_event()
  local closed=false
  local function on_request(err,name)
    if closed or err or not name or not name:match("^%d+%.req$") then return end
    local request=vim.fs.joinpath(dir,name)
    if not uv.fs_stat(request) then return end
    local ok,value=pcall(function() return vim.json.encode(snapshot(media,buffers())) end)
    if not ok then value='{"screen":true}' end
    local tmp=request..".tmp"
    local file=uv.fs_open(tmp,"wx",384)
    if not file then return end
    local written=uv.fs_write(file,value,0)
    uv.fs_close(file)
    if written~=#value or not uv.fs_stat(request) or not uv.fs_rename(tmp,request..".json") then
      uv.fs_unlink(tmp)
    end
  end
  if not watch or not watch:start(dir,{},vim.schedule_wrap(on_request)) then
    if watch then watch:close() end
    uv.fs_rmdir(dir)
    return
  end
  api.nvim_create_autocmd("VimLeavePre",{once=true,callback=function()
    closed=true
    watch:stop();watch:close()
    uv.fs_rmdir(dir)
  end})
end
