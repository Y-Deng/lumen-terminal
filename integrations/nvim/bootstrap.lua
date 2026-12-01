-- LumenIced isolated LazyVim entry, before the supplied init.lua.
assert(vim.env.TERM_PROGRAM == "LumenIced", "Use the bundled Lumen launcher")
assert(vim.env.LUMEN_NVIM_PROFILE and vim.env.LUMEN_NVIM_PLUGINS, "Missing isolated runtime")
vim.opt.runtimepath = { vim.env.LUMEN_NVIM_PROFILE, vim.env.VIMRUNTIME }
vim.opt.packpath = { vim.env.VIMRUNTIME }
vim.o.exrc = false
local lumen = dofile(vim.env.LUMEN_NVIM_PLUGIN)
-- Apply before the first TeX syntax load, even with an existing user profile.
lumen.configure_syntax()
-- Register before the first file is read, not after binary data reaches the TUI.
lumen.install_image_reader()
vim.api.nvim_create_autocmd("VimEnter", { once = true, callback = function()
  lumen.setup()
  dofile(vim.fs.joinpath(vim.fs.dirname(vim.env.LUMEN_NVIM_PLUGIN), "lcode.lua")).setup()
end })
