-- Invoked by the isolated launcher; no external installs, user files or UI automation.
-- Headless Neovim has no UIEnter; explicitly exercise LazyVim's deferred setup.
vim.api.nvim_create_autocmd("VimEnter", { once = true, callback = function()
  vim.api.nvim_exec_autocmds("UIEnter", { modeline = false })
  -- Give blink's deferred insert mappings time to attach before synchronous feedkeys.
  require("lazy").load({ plugins = { "blink.cmp" } })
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

    -- Inspect the insertion point before Esc moves the cursor back a character.
    vim.cmd("enew")
    local observed
    vim.keymap.set("i", "<F5>", function()
      observed = { vim.api.nvim_get_current_line(), vim.api.nvim_win_get_cursor(0)[2] }
    end, { buffer = true })
    local function check(initial, keys, expected, byte)
      observed = nil
      vim.api.nvim_buf_set_lines(0, 0, -1, false, { initial })
      vim.api.nvim_win_set_cursor(0, { 1, 0 })
      vim.fn.feedkeys(vim.keycode(keys .. "<F5><Esc>"), "xt")
      assert(vim.deep_equal(observed, { expected, byte }),
        vim.bo.filetype .. " " .. keys .. " gave " .. vim.inspect(observed))
    end
    for _, ft in ipairs({ "tex", "plaintex", "latex", "markdown" }) do
      vim.bo.filetype = ft
      check("", "i$", "$$", 1)
      check("中文", "a$", "中$$文", 4)
      check("word", "i$", "$$word", 1)
      check("", "i$x$!", "$x$!", 4)
      check("", "i$x^2<Tab>!", "$x^2$!", 6)
      check("中文", "a$x<Tab>", "中$x$文", 6)
      check("$$x$$", "03li<Tab>", "$$x$$", 5)
      check("$a$ and $b$", "$i<Tab>", "$a$ and $b$", 11)
      check("$x$", "i<Tab>", "  $x$", 2)
      check("", "i\\$", "\\$", 2)
      check("", "i\\\\$", "\\\\$$", 3)
      check("", "i$<BS>", "", 0)
      assert(vim.v.errmsg == "", "Pairing error: " .. vim.v.errmsg)
      -- The bundled Markdown ftplugin silently unmaps optional motions on
      -- teardown, which can set v:errmsg even with a stock profile.
      vim.bo.filetype = "text"
      vim.v.errmsg = ""
      check("", "i$", "$", 1)
      check("$x$", "$i<Tab>", "$x  $", 4)
      assert(vim.fn.maparg("$", "i") == "", "Math mapping leaked into plain text")
    end
    assert(vim.v.errmsg == "", "Pairing error: " .. vim.v.errmsg)
  end)
  local report = { passed = ok, error = ok and vim.NIL or tostring(err), messages = vim.fn.execute("messages"),
    config = vim.fn.stdpath("config"), data = vim.fn.stdpath("data"),
    plugins = vim.tbl_keys(require("lazy.core.config").plugins) }
  vim.fn.writefile({vim.json.encode(report)}, assert(vim.env.LUMEN_TEST_REPORT))
  vim.cmd(ok and "qa!" or "cquit 1")
end, 1500)
