-- Lumen 0.2: real Neovim + viewport-anchored math/images over OSC 777.
-- No HTTP server, remote image fetching, shell commands, or user-config writes.
local M = {}
local ns = vim.api.nvim_create_namespace("lumen.rich")
local state = { enabled = false, pending = false, buffers = {}, images = {}, last = nil }
local options = { math_rows = 5, image_rows = 12, debounce = 45 }
local image_mimes = { png = "image/png", jpg = "image/jpeg", jpeg = "image/jpeg", webp = "image/webp", gif = "image/gif", svg = "image/svg+xml" }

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
    elseif single and #single > 0 and #single <= 8192 then
      blocks[#blocks + 1] = { first = i, last = i, kind = "math", source = single }
    elseif opener == "$$" or opener == "\\[" then
      local closer = opener == "$$" and "$$" or "\\]"
      local ending = i + 1
      while ending <= #lines and ending - i <= 30 and vim.trim(lines[ending]) ~= closer do ending = ending + 1 end
      if ending <= #lines and vim.trim(lines[ending]) == closer then
        local parts = {}
        for row = i + 1, ending - 1 do parts[#parts + 1] = lines[row] end
        local source = table.concat(parts, "\n")
        if #source > 0 and #source <= 8192 then blocks[#blocks + 1] = { first = i, last = ending, kind = "math", source = source } end
        i = ending
      end
    else
      local alt, path = line:match("^%s*!%[(.-)%]%((.-)%)%s*$")
      if path then blocks[#blocks + 1] = { first = i, last = i, kind = "image", path = path, alt = alt:sub(1, 200) } end
    end
    i = i + 1
  end
  return blocks
end

local function image_for(buf, relative)
  local path = relative:gsub("^<(.*)>$", "%1")
  -- Never open URLs or network shares simply because a document mentions them.
  if path:match("^[/\\][/\\]") or (path:match("^[%a][%w+.-]*:") and not path:match("^%a:[/\\]")) then return nil end
  local ext = path:match("%.([^./\\]+)$")
  local mime = ext and image_mimes[ext:lower()]
  if not mime then return nil end
  if not path:match("^[/\\]") and not path:match("^%a:[/\\]") then
    path = vim.fn.fnamemodify(vim.api.nvim_buf_get_name(buf), ":h") .. "/" .. path
  end
  local stat = vim.uv.fs_stat(path)
  if not stat or stat.type ~= "file" or stat.size > 524288 then return nil end
  local key = path .. ":" .. stat.size .. ":" .. stat.mtime.sec .. ":" .. stat.mtime.nsec
  if state.images[key] then return state.images[key] end
  local file = io.open(path, "rb")
  if not file then return nil end
  local data = file:read(524289); file:close()
  if not data or #data > 524288 then return nil end
  local image = { data = vim.base64.encode(data), mime = mime }
  -- A small bounded cache; no persistence outside Neovim's memory.
  if vim.tbl_count(state.images) >= 12 then state.images = {} end
  state.images[key] = image
  return image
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
    local image = block.kind == "image" and image_for(buf, block.path) or nil
    if block.kind == "math" or image then
      if image then block.data, block.mime = image.data, image.mime end
      local desired = block.kind == "math" and options.math_rows or options.image_rows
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
        local first = vim.fn.screenpos(win, block.first, 1)
        local last_line = vim.api.nvim_buf_get_lines(info.buf, block.last - 1, block.last, false)[1] or ""
        local last = vim.fn.screenpos(win, block.last, math.max(1, #last_line))
        local height = last.row - first.row + 1 + block.extra
        local col = origin[2] - 1 + win_info.textoff
        if first.row > 0 and last.row > 0 and first.row >= origin[1] and first.row - 1 + height <= bottom
          and height > 0 and height <= 40 and width > 0 and #items < 24 then
          local cost = #(block.data or block.source or "")
          if budget + cost <= 900000 then
            budget = budget + cost
            items[#items + 1] = { id = win .. ":" .. info.buf .. ":" .. block.first, kind = block.kind,
              row = first.row - 1, col = col, width = width, height = height,
              source = block.source, data = block.data, mime = block.mime, alt = block.alt }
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
  for _, key in ipairs({ "math_rows", "image_rows" }) do options[key] = math.max(1, math.min(40, math.floor(tonumber(options[key]) or 5))) end
  options.debounce = math.max(16, math.min(1000, tonumber(options.debounce) or 45))
  if vim.env.TERM_PROGRAM ~= "Lumen" then return M end
  state.enabled = true
  local group = vim.api.nvim_create_augroup("LumenRichPreview", { clear = true })
  vim.api.nvim_create_autocmd({ "BufWinEnter", "TextChanged", "TextChangedI", "CursorMoved", "CursorMovedI", "WinScrolled", "VimResized", "WinResized", "ModeChanged", "WinEnter", "WinClosed", "ColorScheme" }, { group = group, callback = M.refresh })
  vim.api.nvim_create_autocmd("VimLeavePre", { group = group, callback = function() emit({}, true) end })
  vim.api.nvim_create_autocmd("BufWipeout", { group = group, callback = function(args) state.buffers[args.buf] = nil end })
  vim.api.nvim_create_user_command("LumenToggle", function() if state.enabled then M.disable() else state.enabled = true; M.refresh() end end, { force = true })
  vim.api.nvim_create_user_command("LumenRefresh", function()
    for buf in pairs(state.buffers) do if vim.api.nvim_buf_is_valid(buf) then vim.api.nvim_buf_clear_namespace(buf, ns, 0, -1) end end
    state.images = {}; state.buffers = {}; M.refresh()
  end, { force = true })
  M.refresh()
  return M
end

return M
