local root = assert(vim.env.LUMEN_SOURCE)
local M = dofile(root .. "/integrations/nvim/lcode.lua")
local temp = vim.fn.tempname()
vim.fn.mkdir(temp, "p")
local project = temp .. "/project 中文 [x]"
vim.fn.mkdir(project, "p")
local file = project .. "/sample.tex"
vim.fn.writefile({"disk remains unchanged"}, file)
vim.cmd.cd(vim.fn.fnameescape(project))
vim.cmd.edit(vim.fn.fnameescape(file))
local buf = vim.api.nvim_get_current_buf()
vim.api.nvim_buf_set_lines(buf, 0, -1, false, {"alpha 中文 omega", "beta\tvalue", "last line"})
local function pos(line, col) return { buf, line, col, 0 } end
local passed = {}
local function pass(message) passed[#passed + 1] = message end
local ok, err = pcall(function()
  local c = M.capture("v", pos(1, 7), pos(1, 10))
  assert(c.ranges[1].text == "中文")
  assert(c.ranges[1].start.byteColumn == 7 and c.ranges[1]["end"].byteColumn == 12)
  assert(c.ranges[1].start.column == 7 and c.ranges[1]["end"].column == 8)
  assert(c.modified and c.file == vim.fs.normalize(file))
  pass("Unicode character selection reports inclusive byte and Unicode columns")
  local reversed = M.capture("v", pos(1, 10), pos(1, 7))
  assert(vim.deep_equal(c.ranges, reversed.ranges))
  pass("Reverse visual selection is normalized")
  local multi = M.capture("v", pos(1, 7), pos(2, 4))
  assert(multi.ranges[1].text == "中文 omega\nbeta")
  assert(multi.ranges[1]["end"].line == 2)
  pass("Multi-line selection preserves current buffer contents")
  local line = M.capture("V", pos(2, 1), pos(2, 1))
  assert(line.ranges[1].text == "beta\tvalue")
  pass("Linewise selection includes the full line with tabs")
  local block = M.capture("\22", pos(1, 1), pos(2, 5))
  assert(#block.ranges == 2 and block.ranges[1].text == "alpha 中")
  assert(block.ranges[2].start.line == 2 and #block.ranges[2].text == 5)
  pass("Block selection keeps each row's own range and tab expansion")
  vim.o.selection = "exclusive"
  local exclusive = M.capture("v", pos(1, 1), pos(1, 5))
  assert(exclusive.ranges[1].text == "alph")
  vim.o.selection = "inclusive"
  pass("Exclusive selection respects Neovim's selection option")
  vim.api.nvim_win_set_cursor(0, {3, 2})
  assert(M.capture("n").ranges[1].text == "last line")
  pass("Normal mode captures the current line")
  local sender = temp .. "/lumen-preview-sender"
  vim.fn.mkdir(sender, "p")
  for i = 1, 4200 do vim.fn.writefile({}, temp .. string.format("/aaa-unrelated-%05d.tmp", i)) end
  local function descriptor(name, id, cwd, time)
    local pane = temp .. "/lumen-preview-" .. name
    local inbox = "lcode-editor-" .. id
    vim.fn.mkdir(pane .. "/" .. inbox, "p")
    vim.fn.writefile({vim.json.encode({v=1,id=id,inbox=inbox,pid=vim.fn.getpid(),cwd=cwd,title=name,ready=true,updatedAt=time or os.time()*1000})},pane .. "/lcode-editor.json")
  end
  descriptor("one", string.rep("a",32), c.cwd)
  descriptor("two", string.rep("b",32), c.cwd)
  descriptor("other", string.rep("c",32), M.canonical(temp))
  descriptor("expired", string.rep("d",32), c.cwd, 1)
  local targets = M.targets(c.cwd, sender)
  assert(#targets == 2)
  pass("Only live targets in the same canonical directory are discoverable")
  pass("Targets after 4200 unrelated temp entries are still discovered")
  local kill = vim.uv.kill
  vim.uv.kill = function() return nil, "EPERM: operation not permitted" end
  local denied_ok, denied = pcall(M.targets, c.cwd, sender)
  vim.uv.kill = function() return nil, "ESRCH: no such process" end
  local dead_ok, dead = pcall(M.targets, c.cwd, sender)
  vim.uv.kill = kill
  assert(denied_ok and #denied == 2 and dead_ok and #dead == 0)
  pass("Fresh permission-denied targets remain discoverable while absent processes are rejected")
  local done, delivered = false, false
  M.deliver(c, targets[1], function(success) done=true; delivered=success end)
  local request = vim.fs.dir(targets[1].path)()
  assert(request and request:match("^[a-f0-9]+%.json$"))
  local payload = vim.json.decode(table.concat(vim.fn.readfile(targets[1].path .. "/" .. request), "\n"))
  assert(payload.ranges[1].text == "中文" and payload.target == targets[1].id)
  local ack = targets[1].path .. "/" .. payload.id .. ".ack.json"
  vim.fn.writefile({vim.json.encode({v=1,id=payload.id,ok=true})},ack)
  assert(vim.wait(1500,function() return done end,20) and delivered)
  assert(not vim.uv.fs_stat(ack))
  pass("Atomic request uses a target nonce and waits for matching acknowledgement")
  vim.env.LUMEN_MEDIA_DIR = sender
  local selected = false
  vim.ui.select = function(items, _, _) selected = #items == 2 end
  M.send("n")
  assert(selected)
  pass("Multiple matching lcode panes require explicit target selection")
  assert(vim.fn.readfile(file)[1] == "disk remains unchanged" and vim.bo.modified)
  pass("Sending context never saves or changes the source file")
  vim.g.mapleader = " "
  M.setup()
  assert(vim.fn.maparg("<leader>coc", "x") ~= "" and vim.fn.exists(":LcodeSend") == 2)
  pass("Visual and normal shortcut plus ranged command are installed")
end)
local report = {passed=passed,error=ok and vim.NIL or tostring(err),scope="Neovim selection, discovery and transport; no real model"}
vim.fn.writefile({vim.json.encode(report)},assert(vim.env.LUMEN_TEST_REPORT))
for _, message in ipairs(passed) do print("PASS: "..message) end
if not ok then print(tostring(err)) end
-- Only this fixture's owned temporary tree is removed.
vim.fn.delete(temp,"rf")
vim.cmd(ok and "qa!" or "cquit 1")
