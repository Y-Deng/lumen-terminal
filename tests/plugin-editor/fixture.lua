-- Disposable headless editor. No files from the active user profile are read.
local api, media = vim.api, assert(vim.env.LUMEN_MEDIA_DIR)
local editor = dofile(assert(vim.env.LUMEN_EDITOR_SOURCE))
vim.opt.hidden = true
vim.cmd.edit("data.tex")
local token = vim.env.LUMEN_NAV_TOKEN
editor.setup()
assert(not vim.env.LUMEN_NAV_TOKEN)
local reported
api.nvim_ui_send = function(bytes)
  reported = vim.json.decode(assert(bytes:match("^\27%]777;lumen;(.*)\7$")))
  assert(reported.navToken == token)
  reported.navToken = nil
  reported.cursor = api.nvim_win_get_cursor(0)
  vim.fn.writefile({vim.json.encode(reported)}, vim.fs.joinpath(media, reported.event..".json"))
end
if vim.env.LUMEN_TEST_NAV == "broken" then
  assert(not pcall(vim.cmd, "LumenReturn") and not reported)
else
  vim.cmd("LumenReturn")
  assert(reported.event == "return")
  vim.uv.fs_unlink(vim.fs.joinpath(media,"return.json"))
end
api.nvim_buf_set_lines(0, 0, -1, false, {"2, 4, 6, 8", "中文 ABC"})
local original = api.nvim_get_current_buf()
api.nvim_win_set_cursor(0, {1, 0})
if vim.env.LUMEN_TEST_NAV == "normal" then vim.cmd.normal({args={"V"}, bang=true}) end
local function signal(name)
  local file = vim.fs.joinpath(media, name)
  if not vim.uv.fs_stat(file) then return false end
  vim.uv.fs_unlink(file)
  return true
end
local function stopped()
  if signal("choose") then
    local old = vim.ui.select
    vim.ui.select = function(items, _, callback)
      local selected
      for _, item in ipairs(items) do
        if item.title == "Pi B" then selected = item end
      end
      assert(selected)
      vim.fn.writefile({#items.." "..selected.title}, vim.fs.joinpath(media, "chosen"))
      callback(selected)
    end
    editor.send()
    vim.ui.select = old
  end
  if signal("send") then editor.send() end
  if signal("lcode") then vim.cmd("1LcodeSend") end
  if signal("back") then vim.cmd("LcodeReturn") end
  if signal("save") then
    for _ = 1, 12 do api.nvim_exec_autocmds("BufWritePost", {buffer=0}) end
  end
  if signal("outside") then
    vim.cmd.normal({args={"\27"}, bang=true})
    vim.cmd.edit("../../private")
    vim.fn.writefile({}, vim.fs.joinpath(media, "outside.done"))
  end
  if signal("restore") then
    api.nvim_set_current_buf(original)
    api.nvim_win_set_cursor(0, {1, 0})
    vim.cmd.normal({args={"V"}, bang=true})
    vim.fn.writefile({}, vim.fs.joinpath(media, "restore.done"))
  end
  return signal("stop")
end
vim.fn.writefile({"ready"}, vim.fs.joinpath(media, "ready"))
vim.wait(60000, stopped, 20)
vim.fn.writefile({vim.json.encode({
  register=vim.fn.getreg("l"), original=api.nvim_buf_get_lines(original,0,-1,false),
  current=api.nvim_buf_get_lines(0,0,-1,false), scratch=vim.bo.buftype == "nofile",
  cleanup=vim.fn.exists("#LumenEditorEvents") == 0,
})},vim.fs.joinpath(media,"report.json"))
vim.cmd("qa!")
