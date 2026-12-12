-- Loaded by the packaged LazyVim inside a real Lumen PTY, before Lcode starts.
vim.defer_fn(function()
  local fixture = assert(vim.env.LUMEN_LCODE_FIXTURE)
  local navigation = vim.env.LUMEN_LCODE_NAVIGATION_CHECK ~= nil
  local directory = navigation and vim.fs.joinpath(fixture, "project/edit") or fixture
  local file = vim.fs.joinpath(directory, "context 中文 [x].tex")
  local ok, err = pcall(function()
    assert(package.loaded["lazyvim.config"], "Packaged LazyVim missing")
    assert(vim.fn.maparg("<leader>coc", "x") ~= "", "Bootstrap shortcut missing")
    if navigation then vim.cmd.cd(vim.fn.fnameescape(directory)) end
    vim.cmd.edit(vim.fn.fnameescape(file))
    local lines = {"UNSAVED_CONTEXT 中文 $x^2$"}
    if navigation then
      vim.list_extend(lines, {"", "αbcde jump target", "",
        "\\includegraphics{../figures/fixture.png}", "",
        "\\usetikzlibrary{calc,decorations.pathmorphing}",
        "\\begin{tikzpicture}",
        "\\fill[green] (0,0) rectangle ($(0,0)+(2,1)$);",
        "\\draw[decorate,decoration=snake] (0,0.3) -- (2,0.3);",
        "\\draw[decorate,decoration=coil] (0,0.6) -- (2,0.6);"})
      for _=1,60 do lines[#lines+1]="% long TikZ source" end
      vim.list_extend(lines, {"\\end{tikzpicture}", "", "end fixture"})
    end
    vim.api.nvim_buf_set_lines(0, 0, -1, false, lines)
    vim.bo.filetype = "tex"
    if navigation then
      local buf = vim.api.nvim_get_current_buf()
      vim.api.nvim_create_autocmd("CursorMoved", { buffer=buf, callback=function()
        local pos = vim.api.nvim_win_get_cursor(0)
        if pos[1] == 3 then
          local data = {line=pos[1],byteColumn=pos[2],cwd=vim.fn.getcwd(),file=vim.api.nvim_buf_get_name(buf),
            modified=vim.bo[buf].modified, diskUnchanged=vim.fn.readfile(file)[1]=="original disk content"}
          vim.fn.writefile({vim.json.encode(data)},vim.fs.joinpath(fixture,"editor-jumped.json"))
        end
      end })
    end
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
