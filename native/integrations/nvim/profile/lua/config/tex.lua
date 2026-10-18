-- LaTeX SyncTeX keybindings
-- Requires starting nvim with: nvim --listen /tmp/nvim-latex

-- Forward search: <leader>lv → jump to current line in Zathura
vim.api.nvim_create_autocmd("FileType", {
  pattern = "tex",
  callback = function()
    vim.keymap.set("n", "<leader>lv", function()
      local line = vim.fn.line(".")
      local col = vim.fn.col(".")
      local file = vim.fn.expand("%")
      local pdf = vim.fn.fnamemodify(file, ":r") .. ".pdf"
      vim.fn.jobstart({
        "zathura",
        "--synctex-forward=" .. line .. ":" .. col .. ":" .. file,
        "build/" .. pdf,
      }, { detach = true })
    end, { desc = "Forward sync to Zathura", buffer = true })
  end,
})
