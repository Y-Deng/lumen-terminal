-- Lumen Iced: native math previews over OSC 777; file image loading disabled.
-- No HTTP server, remote image fetching, shell commands, or user-config writes.
local M = {}
local ns = vim.api.nvim_create_namespace("lumen.rich")
local state = { enabled = false, pending = false, buffers = {}, last = nil }
local options = { math_rows = 5, debounce = 45 }

local function emit(items, force)
  local normal = vim.api.nvim_get_hl(0, { name = "Normal", link = false })
  local frame = { v = 1, owner = "nvim", cols = vim.o.columns, rows = vim.o.lines,
    background = normal.bg and string.format("#%06x", normal.bg) or "#14181b",
    foreground = normal.fg and string.format("#%06x", normal.fg) or "#d6dedc", items = items }
  local encoded = vim.base64.encode(vim.json.encode(frame))
  if #encoded > 1499900 then return end
  -- Send even unchanged geometry after keyboard input: the terminal hides stale frames.
  if force or encoded ~= state.last then
    io.stdout:write("\27]777;lumen;" .. encoded .. "\7")
    io.stdout:flush()
    state.last = encoded
  end
end

local function escaped(line, pos)
  local n = 0
  while pos > 1 and line:sub(pos - 1, pos - 1) == "\\" do n = n + 1; pos = pos - 1 end
  return n % 2 == 1
end

-- Byte columns are intentional: screenpos() accepts UTF-8 byte indices.
local function inline_math(line, row, blocks)
  local pos = 1
  while pos <= #line do
    local ch = line:sub(pos, pos)
    if ch == "`" and not escaped(line, pos) then
      local ticks = line:match("^`+", pos)
      local close = line:find(ticks, pos + #ticks, true)
      pos = close and close + #ticks or #line + 1
    elseif not escaped(line, pos) and (ch == "$" or line:sub(pos, pos + 1) == "\\(") then
      local dollar = ch == "$"
      local size = dollar and 1 or 2
      local closing = dollar and "$" or "\\)"
      local start = pos + size
      local finish = line:find(closing, start, true)
      while finish and escaped(line, finish) do finish = line:find(closing, finish + size, true) end
      local source = finish and line:sub(start, finish - 1) or ""
      -- No $$, whitespace delimiters, or currency-only pairs such as $5 and $10.
      if finish and #source > 0 and #source <= 4096 and not source:find("$", 1, true)
        and (not dollar or (not source:match("^%s") and not source:match("%s$")
          and not line:sub(finish + 1, finish + 1):match("%d") and line:sub(pos - 1, pos - 1) ~= "$"
          and line:sub(finish + 1, finish + 1) ~= "$")) then
        blocks[#blocks + 1] = { first = row, last = row, kind = "math", source = source,
          inline = true, start_col = pos, end_col = finish + size - 1, extra = 0 }
        pos = finish + size
      else pos = pos + size end
    else pos = pos + 1 end
  end
end

function M.scan_lines(lines)
  local blocks, i, fence = {}, 1, nil
  while i <= #lines do
    local line = lines[i]
    local single = line:match("^%s*%$%$(.-)%$%$%s*$")
    local opener = vim.trim(line)
    local marker = line:match("^%s*(```+)") or line:match("^%s*(~~~+)")
    if fence then
      if marker and marker:sub(1, 1) == fence:sub(1, 1) and #marker >= #fence and vim.trim(line) == marker then fence = nil end
    elseif marker then
      fence = marker
    elseif single and #single > 0 and #single <= 4096 then
      blocks[#blocks + 1] = { first = i, last = i, kind = "math", source = single }
    elseif opener == "$$" or opener == "\\[" then
      local closer = opener == "$$" and "$$" or "\\]"
      local ending = i + 1
      while ending <= #lines and ending - i <= 30 and vim.trim(lines[ending]) ~= closer do ending = ending + 1 end
      if ending <= #lines and vim.trim(lines[ending]) == closer then
        local parts = {}
        for row = i + 1, ending - 1 do parts[#parts + 1] = lines[row] end
        local source = table.concat(parts, "\n")
        if #source > 0 and #source <= 4096 then blocks[#blocks + 1] = { first = i, last = ending, kind = "math", source = source } end
        i = ending
      end
    else
      inline_math(line, i, blocks)
    end
    i = i + 1
  end
  return blocks
end

local function blocks_for(buf)
  local tick = vim.api.nvim_buf_get_changedtick(buf)
  if state.buffers[buf] and state.buffers[buf].tick == tick then return state.buffers[buf].blocks end
  vim.api.nvim_buf_clear_namespace(buf, ns, 0, -1)
  -- Bound scanning work for interactive editing of very large/generated files.
  if vim.api.nvim_buf_line_count(buf) > 20000 or vim.api.nvim_buf_get_offset(buf, vim.api.nvim_buf_line_count(buf)) > 2097152 then
    state.buffers[buf] = { tick = tick, blocks = {} }; return {}
  end
  local blocks = M.scan_lines(vim.api.nvim_buf_get_lines(buf, 0, -1, false))
  local usable = {}
  for _, block in ipairs(blocks) do
    if block.kind == "math" then
      local desired = block.inline and 1 or options.math_rows
      block.extra = math.max(0, desired - (block.last - block.first + 1))
      local virtual = {}
      for _ = 1, block.extra do virtual[#virtual + 1] = { { "", "Normal" } } end
      if #virtual > 0 then vim.api.nvim_buf_set_extmark(buf, ns, block.last - 1, 0, { virt_lines = virtual, strict = false }) end
      usable[#usable + 1] = block
    end
  end
  state.buffers[buf] = { tick = tick, blocks = usable }
  return usable
end

local function update()
  if not state.enabled then return end
  local wins = vim.api.nvim_list_wins()
  -- Do not cover completion, command-line, visual selection, or floating windows.
  local mode = vim.api.nvim_get_mode().mode
  if mode ~= "n" or vim.fn.pumvisible() == 1 then emit({}, true); return end
  for _, win in ipairs(wins) do
    if vim.api.nvim_win_get_config(win).relative ~= "" then emit({}, true); return end
  end
  local prepared = {}
  for _, win in ipairs(wins) do
    local buf = vim.api.nvim_win_get_buf(win)
    if vim.bo[buf].buftype == "" then prepared[win] = { buf = buf, blocks = blocks_for(buf) } end
  end
  vim.cmd("redraw")
  local items, budget = {}, 0
  for _, win in ipairs(wins) do
    local info = prepared[win]
    if info then
      local origin = vim.fn.win_screenpos(win)
      local bottom = origin[1] - 1 + vim.api.nvim_win_get_height(win)
      local win_info = vim.fn.getwininfo(win)[1]
      local width = vim.api.nvim_win_get_width(win) - win_info.textoff
      for _, block in ipairs(info.blocks) do
        local first = vim.fn.screenpos(win, block.first, block.start_col or 1)
        local last_line = vim.api.nvim_buf_get_lines(info.buf, block.last - 1, block.last, false)[1] or ""
        local last = vim.fn.screenpos(win, block.last, block.end_col or math.max(1, #last_line))
        local height = last.row - first.row + 1 + block.extra
        local col = origin[2] - 1 + win_info.textoff
        local item_width = width
        local visible = true
        if block.inline then
          item_width = last.endcol - first.col + 1
          col = first.col - 1
          -- Never cover neighboring prose, wrapped source, folds, or a concealed span.
          local source_text = last_line:sub(block.start_col, block.end_col)
          visible = first.row == last.row and item_width == vim.fn.strdisplaywidth(source_text)
            and col >= origin[2] - 1 + win_info.textoff and col + item_width <= origin[2] - 1 + win_info.textoff + width
          local cursor = vim.api.nvim_win_get_cursor(win)
          if win == vim.api.nvim_get_current_win() and cursor[1] == block.first
            and cursor[2] + 1 >= block.start_col and cursor[2] + 1 <= block.end_col then visible = false end
        end
        if first.row > 0 and last.row > 0 and first.row >= origin[1] and first.row - 1 + height <= bottom
          and visible and height > 0 and height <= 40 and item_width > 0 and #items < 24 then
          local cost = #(block.source or "")
          if budget + cost <= 900000 then
            budget = budget + cost
            items[#items + 1] = { id = win .. ":" .. info.buf .. ":" .. block.first, kind = block.kind,
              row = first.row - 1, col = col, width = item_width, height = height,
              source = block.source, inline = block.inline or false }
          end
        end
      end
    end
  end
  emit(items, true)
end

function M.refresh()
  if not state.enabled or state.pending then return end
  state.pending = true
  vim.defer_fn(function()
    state.pending = false
    local ok, err = pcall(update)
    if not ok then emit({}, true); vim.schedule(function() vim.notify("Lumen: " .. tostring(err), vim.log.levels.WARN) end) end
  end, options.debounce)
end

function M.disable()
  state.enabled = false
  for buf in pairs(state.buffers) do if vim.api.nvim_buf_is_valid(buf) then vim.api.nvim_buf_clear_namespace(buf, ns, 0, -1) end end
  state.buffers = {}; emit({}, true)
end

function M.setup(opts)
  options = vim.tbl_extend("force", options, opts or {})
  for _, key in ipairs({ "math_rows" }) do options[key] = math.max(1, math.min(40, math.floor(tonumber(options[key]) or 5))) end
  options.debounce = math.max(16, math.min(1000, tonumber(options.debounce) or 45))
  if vim.env.TERM_PROGRAM ~= "LumenIced" then return M end
  state.enabled = true
  local group = vim.api.nvim_create_augroup("LumenRichPreview", { clear = true })
  vim.api.nvim_create_autocmd({ "BufWinEnter", "TextChanged", "TextChangedI", "CursorMoved", "CursorMovedI", "WinScrolled", "VimResized", "WinResized", "ModeChanged", "WinEnter", "WinClosed", "ColorScheme" }, { group = group, callback = M.refresh })
  vim.api.nvim_create_autocmd("VimLeavePre", { group = group, callback = function() emit({}, true) end })
  vim.api.nvim_create_autocmd("BufWipeout", { group = group, callback = function(args) state.buffers[args.buf] = nil end })
  vim.api.nvim_create_user_command("LumenToggle", function() if state.enabled then M.disable() else state.enabled = true; M.refresh() end end, { force = true })
  vim.api.nvim_create_user_command("LumenRefresh", function()
    for buf in pairs(state.buffers) do if vim.api.nvim_buf_is_valid(buf) then vim.api.nvim_buf_clear_namespace(buf, ns, 0, -1) end end
    state.buffers = {}; M.refresh()
  end, { force = true })
  M.refresh()
  return M
end

return M
