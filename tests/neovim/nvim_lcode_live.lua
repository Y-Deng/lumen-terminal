-- Run only against the isolated Lcode acceptance fixture.
local M = dofile(assert(vim.env.LUMEN_TEST_PLUGIN))
local file = assert(vim.env.LUMEN_TEST_FILE)
vim.cmd.cd(vim.fn.fnameescape(assert(vim.env.LUMEN_TEST_CWD)))
vim.cmd.edit(vim.fn.fnameescape(file))
vim.api.nvim_buf_set_lines(0, 0, -1, false, {"UNSAVED_CONTEXT 中文 $x^2$"})
vim.bo.filetype = "tex"
vim.g.mapleader = " "
M.setup()
local result
vim.notify = function(message, level) result = {message=message,ok=level==vim.log.levels.INFO} end
vim.cmd("normal! gg0v$")
vim.api.nvim_feedkeys(" coc", "xt", false)
if not vim.wait(7000, function() return result ~= nil end, 20) then result = {ok=false,message="context acknowledgement timed out"} end
result.diskUnchanged = vim.fn.readfile(file)[1] == "original disk content"
result.modified = vim.bo.modified
vim.fn.writefile({vim.json.encode(result)},assert(vim.env.LUMEN_TEST_REPORT))
vim.cmd(result.ok and result.diskUnchanged and result.modified and "qa!" or "cquit 1")
