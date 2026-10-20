-- Options are automatically loaded before lazy.nvim startup
-- Default options that are always set: https://github.com/LazyVim/LazyVim/blob/main/lua/lazyvim/config/options.lua
-- Add any additional options here

-- lua/config/options.lua
vim.opt.expandtab = true
vim.opt.tabstop = 2
vim.opt.shiftwidth = 2
vim.opt.softtabstop = 2

-- 关键：开启基本缩进继承，但关闭"自作聪明"的自动缩进
vim.opt.autoindent = true
vim.opt.smartindent = false -- 必须关闭
vim.opt.cindent = false -- 必须关闭

-- Windows adaptation: use the bundled UTF-8 clipboard helper, not WSL scripts.
if vim.fn.has("win32") == 1 then
  local yank = vim.env.LUMEN_HOME .. "/nvim/bin/win32yank.exe"
  vim.g.clipboard = { name = "Lumen win32yank", cache_enabled = 0,
    copy = { ["+"] = { yank, "-i", "--crlf" }, ["*"] = { yank, "-i", "--crlf" } },
    paste = { ["+"] = { yank, "-o", "--lf" }, ["*"] = { yank, "-o", "--lf" } } }
  return
end

-- Linux/WSLg: use Neovim's native wl-copy/wl-paste or xclip provider detection.
-- Never invoke host Windows PowerShell or a user-specific WSL clipboard script.
