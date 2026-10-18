-- Used by both `nvim [files...]` and the desktop example profile.
-- --clean/-n/-i NONE are supplied by the native launcher, without editing host config.
if vim.env.TERM_PROGRAM ~= "LumenIced" then return end
vim.opt.termguicolors = true
vim.opt.number = true
vim.api.nvim_set_hl(0, "Normal", { fg = "#d6dedc", bg = "#14181b" })
dofile(assert(vim.env.LUMEN_NVIM_PLUGIN, "Missing Lumen plugin path")).setup()
