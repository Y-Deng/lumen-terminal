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

-- Check English spelling while leaving Chinese/CJK text unmarked.
vim.opt.spelllang = { "en", "cjk" }

-- Windows adaptation: use the bundled UTF-8 clipboard helper, not WSL scripts.
if vim.fn.has("win32") == 1 then
  local yank = vim.env.LUMEN_HOME .. "/nvim/bin/win32yank.exe"
  vim.g.clipboard = { name = "Lumen win32yank", cache_enabled = 0,
    copy = { ["+"] = { yank, "-i", "--crlf" }, ["*"] = { yank, "-i", "--crlf" } },
    paste = { ["+"] = { yank, "-o", "--lf" }, ["*"] = { yank, "-o", "--lf" } } }
  return
end

-- Neovim's macOS provider uses the system pbcopy/pbpaste tools.
if vim.fn.has("macunix") == 1 then
  return
end

-- WSL 剪贴板：让 "+ 寄存器走 Windows 剪贴板（UTF-8，避免中文乱码）
-- 复制使用 usr_tools/wsl-clip，粘贴使用 powershell Get-Clipboard
local wsl_clip = vim.fn.stdpath("config") .. "/usr_tools/wsl-clip"
local ps_paste = {
  "powershell.exe",
  "-NoProfile",
  "-Command",
  "[Console]::OutputEncoding = [System.Text.Encoding]::UTF8; Get-Clipboard -Raw",
}
vim.g.clipboard = {
  name = "wsl-clip",
  copy = {
    ["+"] = wsl_clip,
    ["*"] = wsl_clip,
  },
  paste = {
    ["+"] = ps_paste,
    ["*"] = ps_paste,
  },
  cache_enabled = 0,
}
