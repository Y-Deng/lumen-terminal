-- LazyVim skips pairs before words. Math should also work inside prose.
local insert = "<Plug>(LumenMathDollar)"
local close = "<Plug>(LumenMathClose)"

local function dollar()
  if vim.g.minipairs_disable or vim.b.minipairs_disable then return "$" end
  local line, col = vim.api.nvim_get_current_line(), vim.api.nvim_win_get_cursor(0)[2]
  local i = col
  while i > 0 and line:sub(i, i) == "\\" do i = i - 1 end
  if (col - i) % 2 == 1 then return "$" end
  if line:sub(col + 1, col + 1) == "$" then return close end
  return "$$<C-g>U<Left>"
end

local function attach(event)
  local buf = event.buf
  if vim.bo[buf].buftype ~= "" then return end
  -- Let mini.pairs handle the closing key and paired Backspace, not Enter.
  require("mini.pairs").map_buf(buf, "i", close, {
    action = "close", pair = "$$", register = { cr = false },
  })
  -- Apply any preceding keystrokes before the expression checks for a backslash.
  vim.keymap.set("i", "$", "<Ignore>" .. insert, { buffer = buf, desc = "Inline math" })
  vim.keymap.set("i", insert, dollar, { buffer = buf, expr = true })
  vim.b[buf].undo_ftplugin = table.concat({
    vim.b[buf].undo_ftplugin or "",
    "silent! iunmap <buffer> $",
    "silent! iunmap <buffer> " .. insert,
    "call v:lua.MiniPairs.unmap_buf(0, 'i', '" .. close .. "', '$$')",
  }, "|")
end

return {
  {
    "nvim-mini/mini.pairs",
    init = function()
      vim.api.nvim_create_autocmd("FileType", {
        group = vim.api.nvim_create_augroup("LumenMathPairs", { clear = true }),
        pattern = { "tex", "plaintex", "latex", "markdown" },
        callback = attach,
      })
    end,
  },
}
