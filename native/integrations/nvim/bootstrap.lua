-- LumenIced isolated LazyVim entry, before the supplied init.lua.
assert(vim.env.TERM_PROGRAM == "LumenIced", "Use the bundled Lumen launcher")
assert(vim.env.LUMEN_NVIM_PROFILE and vim.env.LUMEN_NVIM_PLUGINS, "Missing isolated runtime")
vim.opt.runtimepath = { vim.env.LUMEN_NVIM_PROFILE, vim.env.VIMRUNTIME }
vim.opt.packpath = { vim.env.VIMRUNTIME }
vim.o.exrc = false
vim.api.nvim_create_autocmd("VimEnter", { once = true, callback = function()
  dofile(vim.env.LUMEN_NVIM_PLUGIN).setup()
end })
