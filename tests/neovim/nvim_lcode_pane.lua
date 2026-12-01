-- Loaded by the packaged LazyVim inside a real Lumen PTY, before Lcode starts.
vim.defer_fn(function()
  local fixture = assert(vim.env.LUMEN_LCODE_FIXTURE)
  local file = vim.fs.joinpath(fixture, "context 中文 [x].tex")
  local ok, err = pcall(function()
    assert(package.loaded["lazyvim.config"], "Packaged LazyVim missing")
    assert(vim.fn.maparg("<leader>coc", "x") ~= "", "Bootstrap shortcut missing")
    vim.cmd.edit(vim.fn.fnameescape(file))
    vim.api.nvim_buf_set_lines(0, 0, -1, false, {"UNSAVED_CONTEXT 中文 $x^2$"})
    vim.bo.filetype = "tex"
    local notify = vim.notify
    vim.notify = function(message, level, options)
      -- Noice warns about a replaced notify function and includes this filename.
      -- Only the bridge's own messages count as a selection acknowledgement.
      if message:match("^已加入 lcode") or message:match("^Lcode:") or message:match("^当前目录没有可用的 lcode") then
        local result = {ok=level==vim.log.levels.INFO,message=message,modified=vim.bo.modified,
          diskUnchanged=vim.fn.readfile(file)[1]=="original disk content", realPane=true}
        vim.fn.writefile({vim.json.encode(result)},vim.fs.joinpath(fixture,"editor-neovim.json"))
      end
      return notify(message,level,options)
    end
  end)
  vim.fn.writefile({vim.json.encode({ok=ok,error=ok and vim.NIL or tostring(err),cwd=vim.fn.getcwd()})},vim.fs.joinpath(fixture,"editor-pane-ready.json"))
end,1800)
