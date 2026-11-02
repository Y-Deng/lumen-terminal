local bundle = assert(vim.env.LUMEN_NVIM_PLUGINS, "Missing bundled plugin root")
local lazypath = bundle .. "/lazy.nvim"
if not (vim.uv or vim.loop).fs_stat(lazypath) then
  error("Incomplete Lumen package: lazy.nvim missing; no network or host fallback")
end
vim.opt.rtp:prepend(lazypath)

require("lazy").setup({
  root = bundle,
  local_spec = false,
  rocks = { enabled = false },
  change_detection = { enabled = false, notify = false },
  spec = {
    -- add LazyVim and import its plugins
    { "LazyVim/LazyVim", import = "lazyvim.plugins" },
    -- import/override with your plugins
    { import = "plugins" },
  },
  defaults = {
    -- By default, only LazyVim plugins will be lazy-loaded. Your custom plugins will load during startup.
    -- If you know what you're doing, you can set this to `true` to have all your custom plugins lazy-loaded by default.
    lazy = false,
    -- It's recommended to leave version=false for now, since a lot the plugin that support versioning,
    -- have outdated releases, which may break your Neovim install.
    version = false, -- always use the latest git commit
    -- version = "*", -- try installing the latest stable version for plugins that support semver
  },
  install = { missing = false, colorscheme = { "tokyonight", "habamax" } },
  checker = {
    enabled = false, -- bundled pins are updated with Lumen, never at editor startup
    notify = false, -- notify on update
  }, -- automatically check for plugin updates
  performance = {
    -- Neovim bytecode-cache filenames encode the full plugin path and can exceed
    -- Windows filename/path limits when this portable directory is nested deeply.
    cache = { enabled = false },
    rtp = {
      -- disable some rtp plugins
      disabled_plugins = {
        "gzip",
        -- "matchit",
        -- "matchparen",
        -- "netrwPlugin",
        "tarPlugin",
        "tohtml",
        "tutor",
        "zipPlugin",
      },
    },
  },
})
