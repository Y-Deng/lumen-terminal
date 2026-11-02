-- Invoked by the isolated launcher; no external installs, user files or UI automation.
-- Headless Neovim has no UIEnter; explicitly exercise LazyVim's deferred setup.
vim.api.nvim_create_autocmd("VimEnter", { once = true, callback = function()
  vim.api.nvim_exec_autocmds("UIEnter", { modeline = false })
end })
vim.defer_fn(function()
  local ok, err = pcall(function()
    assert(package.loaded["lazyvim.config"], "LazyVim was not loaded")
    local cfg = require("lazy.core.config")
    assert(vim.fs.normalize(cfg.options.root) == vim.fs.normalize(vim.env.LUMEN_NVIM_PLUGINS), "Wrong plugin root")
    assert(not cfg.options.install.missing and not cfg.options.checker.enabled and not cfg.options.local_spec)
    for name, plugin in pairs(cfg.plugins) do
      assert(vim.uv.fs_stat(plugin.dir), "Missing offline plugin: " .. name)
    end
    assert(vim.fn.maparg("kj", "i"):lower() == "<esc>", "User insert keymap was not loaded: " .. vim.inspect(vim.fn.maparg("kj", "i")))
    assert(vim.fn.maparg("gh", "n") == "^", "User navigation keymap was not loaded")
    assert(vim.fn.maparg("<leader>ft", "n") ~= "", "User floating terminal keymap missing")
    assert(vim.o.tabstop == 2 and not vim.o.smartindent)
    local state = vim.fs.normalize(vim.env.LUMEN_NVIM_STATE)
    for _, key in ipairs({ "config", "data", "state", "cache" }) do
      assert(vim.fs.normalize(vim.fn.stdpath(key)):sub(1,#state) == state, "Host path leak: " .. key)
    end
    assert(vim.v.errmsg == "", "Startup error: " .. vim.v.errmsg)
    assert(vim.fn.exists(":LumenToggle") == 2, "Native integration not loaded")
  end)
  local report = { passed = ok, error = ok and vim.NIL or tostring(err), messages = vim.fn.execute("messages"),
    config = vim.fn.stdpath("config"), data = vim.fn.stdpath("data"),
    plugins = vim.tbl_keys(require("lazy.core.config").plugins) }
  vim.fn.writefile({vim.json.encode(report)}, assert(vim.env.LUMEN_TEST_REPORT))
  vim.cmd(ok and "qa!" or "cquit 1")
end, 1500)
