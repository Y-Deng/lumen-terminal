-- Keymaps are automatically loaded on the VeryLazy event
-- Default keymaps that are always set: https://github.com/LazyVim/LazyVim/blob/main/lua/lazyvim/config/keymaps.lua
-- Add any additional keymaps here
--
--
local map = vim.keymap.set

-- insert mode: kj 退出插入模式，模拟 Helix 的 k + j = normal_mode
map("i", "kj", "<Esc>", { desc = "Exit insert mode" })

-- Space + o / i: 跳转历史，模拟 Helix jump_backward / jump_forward
map("n", "<leader>o", "<C-o>", { desc = "Jump backward" })
map("n", "<leader>i", "<C-i>", { desc = "Jump forward" })

-- Space + n / p: 下一个 / 上一个 buffer, 这两个命令在lazyvim中是shift+ h/l
-- map("n", "<leader>n", "<cmd>bnext<cr>", { desc = "Next buffer" })
-- map("n", "<leader>p", "<cmd>bprevious<cr>", { desc = "Previous buffer" })

-- Shift+v 进入块选择
map("n", "V", "<C-v>", { desc = "Visual block mode" })

-- leader + v 保留字符级 visual
-- map("n", "<leader>v", "v", { desc = "Visual character mode" })

-- 可选：更接近 Helix 的保存 / 退出习惯
-- map("n", "<leader>w", "<cmd>w<cr>", { desc = "Save file" })
-- map("n", "<leader>q", "<cmd>q<cr>", { desc = "Quit window" })

-- g + h: 跳转到本行第一个非空字符，接近 Helix 的行头行为
map({ "n", "x", "o" }, "gh", "^", { desc = "Goto first non-blank character" })

-- g + l: 跳转到本行行尾
map({ "n", "x", "o" }, "gl", "$", { desc = "Goto end of line" })

-- 可选：LSP 常用跳转
map("n", "gd", vim.lsp.buf.definition, { desc = "Goto definition" })
map("n", "gD", vim.lsp.buf.declaration, { desc = "Goto declaration" })
map("n", "gr", vim.lsp.buf.references, { desc = "References" })
map("n", "gi", vim.lsp.buf.implementation, { desc = "Goto implementation" })
map("n", "K", vim.lsp.buf.hover, { desc = "Hover" })

vim.keymap.set("n", "<leader>ft", function()
  local buf = vim.api.nvim_create_buf(false, true)

  local width = math.floor(vim.o.columns * 0.8)
  local height = math.floor(vim.o.lines * 0.7)

  local row = math.floor((vim.o.lines - height) / 2)
  local col = math.floor((vim.o.columns - width) / 2)

  vim.api.nvim_open_win(buf, true, {
    relative = "editor",
    width = width,
    height = height,
    row = row,
    col = col,
    style = "minimal",
    border = "rounded",
  })

  vim.cmd("terminal")
  vim.cmd("startinsert")
end, { desc = "Open floating terminal" })

-- Copy to system clipboard
vim.keymap.set({ "n", "v" }, "<leader>y", '"+y', {
  desc = "Yank to system clipboard",
})

-- Paste from system clipboard
vim.keymap.set({ "n", "v" }, "<leader>p", '"+p', {
  desc = "Paste from system clipboard after cursor",
})

vim.keymap.set({ "n", "v" }, "<leader>P", '"+P', {
  desc = "Paste from system clipboard before cursor",
})
