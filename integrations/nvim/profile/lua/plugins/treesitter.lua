-- lua/plugins/treesitter.lua
return {
  "nvim-treesitter/nvim-treesitter",
  opts = {
    indent = { enable = false }, -- 完全禁用 treesitter 缩进
  },
}
