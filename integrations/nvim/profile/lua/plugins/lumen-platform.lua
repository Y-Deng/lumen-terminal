-- Overrides only in the isolated Lumen profile. The Desktop source is unchanged.
return {
  -- Native OSC formulas own these spans; competing conceal/image overlays are unsafe.
  { "Y-Deng/math-conceal.nvim", enabled = false },
  -- image.nvim requires ImageMagick/libsixel not present in the portable runtime.
  -- Windows convert.exe is a disk utility, NOT an image converter. Use native previews.
  { "3rd/image.nvim", enabled = false },
  { "saghen/blink.cmp", opts = { fuzzy = { implementation = "lua" } } },
  { "nvim-treesitter/nvim-treesitter", build = false,
    opts = function(_, opts) opts.ensure_installed = {}; opts.auto_install = false end },
  { "mason-org/mason.nvim", build = false, opts = function(_, opts) opts.ensure_installed = {} end,
    config = function(_, opts) require("mason").setup(opts) end },
  { "mason-org/mason-lspconfig.nvim", enabled = false },
  { "neovim/nvim-lspconfig", opts = function(_, opts)
    for name, server in pairs(opts.servers or {}) do
      if type(server) == "table" then
        server.mason = false
        local command = ({ lua_ls = "lua-language-server", clangd = "clangd" })[name]
        if command and vim.fn.executable(command) ~= 1 then server.enabled = false end
      end
    end
  end },
  { "folke/snacks.nvim", opts = { scroll = { enabled = false },
    dashboard = { enabled = false }, notifier = { enabled = false } } },
}
