-- Lumen Iced: bounded local image bytes and native math over OSC 777.
-- No HTTP server, remote image fetching, shell commands, or user-config writes.
local M = {}
local ns = vim.api.nvim_create_namespace("lumen.rich")
local state = { enabled = false, pending = false, buffers = {}, image_buffers = {}, last = nil }
local options = { math_rows = 5, inline_rows = 4, image_rows = 8, debounce = 75 }

local function emit(items, force)
  local images, seen, budget, accepted = {}, {}, 0, {}
  for _, item in ipairs(items) do
    if item.kind == "image" then
      local key = item.source
      if not seen[key] and #images < 8 and budget + #key <= 3 * 1024 * 1024 then
        images[#images + 1] = key; seen[key] = #images; budget = budget + #key
      end
      if seen[key] then item.image = seen[key] - 1; item.source = ""; accepted[#accepted + 1] = item end
    else accepted[#accepted + 1] = item end
  end
  local normal = vim.api.nvim_get_hl(0, { name = "Normal", link = false })
  local frame = { v = 1, owner = "nvim", cols = vim.o.columns, rows = vim.o.lines,
    background = normal.bg and string.format("#%06x", normal.bg) or "#14181b",
    foreground = normal.fg and string.format("#%06x", normal.fg) or "#d6dedc", items = accepted, images = images }
  local encoded = vim.base64.encode(vim.json.encode(frame))
  if #encoded > 6 * 1024 * 1024 then return end
  -- Send even unchanged geometry after keyboard input: the terminal hides stale frames.
  if force or encoded ~= state.last then
    -- The UI process owns the terminal stream. stdio writes race its redraws,
    -- especially for JPEG payloads larger than a pipe buffer (Neovim >= 0.12).
    vim.api.nvim_ui_send("\27]777;lumen;" .. encoded .. "\7")
    state.last = encoded
  end
end

function M.inline_height(source)
  -- Display-style operators need real vertical space; never squash a fraction to 20px.
  for _, command in ipairs({ "frac", "dfrac", "tfrac", "int", "iint", "iiint", "oint", "sum", "prod", "begin", "displaystyle" }) do
    if source:find("\\" .. command .. "%f[^%a]") then return options.inline_rows end
  end
  return 1
end

local function image_extension(path)
  return path:lower():match("%.png$") or path:lower():match("%.jpe?g$") or path:lower():match("%.webp$")
end

-- Read only local regular image files, no shell/ImageMagick, URL or network shares.
-- Markdown automatic previews additionally stay inside the document's directory.
function M.read_image(path, directory)
  if type(path) ~= "string" or #path > 4096 or path:find("%z") or path:find("://", 1, true)
    or path:match("^[/\\][/\\]") or not image_extension(path) then return nil, "Unsupported local image path" end
  if directory then
    if path:match("^[/\\]") or path:match("^%a:") then return nil, "Use a relative Markdown image path" end
    path = vim.fs.joinpath(directory, path)
  end
  local real = vim.uv.fs_realpath(path)
  if not real or real:match("^[/\\][/\\]") then return nil, "Image is missing or not local" end
  if directory then
    local root = vim.uv.fs_realpath(directory)
    if not root then return nil, "Missing document directory" end
    root, real = vim.fs.normalize(root), vim.fs.normalize(real)
    local a, b = root .. "/", real
    if vim.fn.has("win32") == 1 then a, b = a:lower(), b:lower() end
    if b:sub(1, #a) ~= a then return nil, "Image is outside the document directory" end
  end
  local stat = vim.uv.fs_stat(real)
  if not stat or stat.type ~= "file" or stat.size <= 0 or stat.size > 2 * 1024 * 1024 then return nil, "Image limit: 2 MiB per file" end
  local fd = vim.uv.fs_open(real, "r", 438)
  if not fd then return nil, "Cannot read image" end
  local data = vim.uv.fs_read(fd, stat.size, 0)
  vim.uv.fs_close(fd)
  if not data or #data ~= stat.size then return nil, "Image changed while reading" end
  if not (data:sub(1, 8) == "\137PNG\13\10\26\10" or data:sub(1, 3) == "\255\216\255"
    or (data:sub(1, 4) == "RIFF" and data:sub(9, 12) == "WEBP")) then return nil, "Invalid image header" end
  return vim.base64.encode(data)
end

function M.install_image_reader()
  local group = vim.api.nvim_create_augroup("LumenLocalImages", { clear = true })
  vim.api.nvim_create_autocmd("BufReadCmd", { group = group, pattern = { "*.png", "*.jpg", "*.jpeg", "*.webp", "*.PNG", "*.JPG", "*.JPEG", "*.WEBP" }, callback = function(args)
    local data, err = M.read_image(vim.api.nvim_buf_get_name(args.buf))
    vim.bo[args.buf].modifiable = true
    vim.api.nvim_buf_set_lines(args.buf, 0, -1, false, { "Lumen image: " .. vim.fn.fnamemodify(args.file, ":t"), data and "[native image preview]" or (err or "Cannot load image") })
    vim.bo[args.buf].buftype = "nofile"; vim.bo[args.buf].bufhidden = "hide"
    vim.bo[args.buf].swapfile = false; vim.bo[args.buf].filetype = "lumenimage"
    vim.bo[args.buf].modified = false; vim.bo[args.buf].modifiable = false; vim.bo[args.buf].readonly = true
    state.image_buffers[args.buf] = vim.api.nvim_buf_get_name(args.buf)
    state.buffers[args.buf] = nil
    M.refresh()
  end })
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
    elseif line:match("^%s*!%[.-%]%((.-)%)%s*$") then
      local path = line:match("^%s*!%[.-%]%((.-)%)%s*$")
      path = path:match("^<(.*)>$") or path
      blocks[#blocks + 1] = { first = i, last = i, kind = "image", path = path }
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
  local blocks = state.image_buffers[buf] and { { kind = "image", first = 2, last = 2, path = state.image_buffers[buf], direct = true } }
    or M.scan_lines(vim.api.nvim_buf_get_lines(buf, 0, -1, false))
  local usable, extra_rows, image_cache, image_count, image_bytes = {}, {}, {}, 0, 0
  for _, block in ipairs(blocks) do
    if block.kind == "image" and block.path then
      local cached = image_cache[block.path]
      if cached == nil and image_count < 8 then
        image_count = image_count + 1
        cached = M.read_image(block.path, not block.direct and vim.fs.dirname(vim.api.nvim_buf_get_name(buf)) or nil)
        if cached and image_bytes + #cached <= 3 * 1024 * 1024 then image_bytes = image_bytes + #cached else cached = false end
        image_cache[block.path] = cached or false
      end
      block.source = cached or nil
    end
    if block.source then
      local desired = block.kind == "image" and options.image_rows or (block.inline and M.inline_height(block.source) or options.math_rows)
      block.extra = math.max(0, desired - (block.last - block.first + 1))
      extra_rows[block.last] = math.max(extra_rows[block.last] or 0, block.extra)
      usable[#usable + 1] = block
    end
  end
  -- One shared reservation per source row, even with several adjacent fractions.
  for row, count in pairs(extra_rows) do
    local virtual = {}
    for _ = 1, count do virtual[#virtual + 1] = { { " ", "Normal" } } end
    if #virtual > 0 then vim.api.nvim_buf_set_extmark(buf, ns, row - 1, 0, { virt_lines = virtual, strict = false }) end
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
  local visible_buffers = {}
  for _, win in ipairs(wins) do
    local buf = vim.api.nvim_win_get_buf(win)
    if vim.bo[buf].buftype == "" or state.image_buffers[buf] then
      visible_buffers[buf] = true; prepared[win] = { buf = buf, blocks = blocks_for(buf) }
    end
  end
  for buf in pairs(state.buffers) do if not visible_buffers[buf] then
    if vim.api.nvim_buf_is_valid(buf) then vim.api.nvim_buf_clear_namespace(buf, ns, 0, -1) end
    state.buffers[buf] = nil
  end end
  vim.cmd("redraw!")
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
        if block.kind == "image" then height = math.min(height, bottom - first.row + 1) end
        if block.inline then
          item_width = last.endcol - first.col + 1
          col = first.col - 1
          -- Never cover neighboring prose, wrapped source, folds, or a concealed span.
          local source_text = last_line:sub(block.start_col, block.end_col)
          visible = first.row == last.row and item_width == vim.fn.strdisplaywidth(source_text)
            and col >= origin[2] - 1 + win_info.textoff and col + item_width <= origin[2] - 1 + win_info.textoff + width
          -- Virtual rows follow the WHOLE buffer line, not just the formula span.
          -- A wrapped prose tail must never be covered by an expanded formula.
          if block.extra > 0 then visible = visible and vim.fn.screenpos(win, block.last, math.max(1, #last_line)).row == first.row end
          local cursor = vim.api.nvim_win_get_cursor(win)
          if win == vim.api.nvim_get_current_win() and cursor[1] == block.first
            and cursor[2] + 1 >= block.start_col and cursor[2] + 1 <= block.end_col then visible = false end
        end
        if first.row > 0 and last.row > 0 and first.row >= origin[1] and first.row - 1 + height <= bottom
          and visible and height > 0 and height <= 40 and item_width > 0 and #items < 24 then
          local cost = #(block.source or "")
          if block.kind == "image" or budget + cost <= 100000 then
            if block.kind == "math" then budget = budget + cost end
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
  for _, key in ipairs({ "math_rows", "image_rows" }) do options[key] = math.max(1, math.min(40, math.floor(tonumber(options[key]) or 5))) end
  options.inline_rows = math.max(1, math.min(8, math.floor(tonumber(options.inline_rows) or 4)))
  options.debounce = math.max(16, math.min(1000, tonumber(options.debounce) or 45))
  if vim.env.TERM_PROGRAM ~= "LumenIced" then return M end
  state.enabled = true
  local group = vim.api.nvim_create_augroup("LumenRichPreview", { clear = true })
  vim.api.nvim_create_autocmd({ "BufWinEnter", "TextChanged", "TextChangedI", "CursorMoved", "CursorMovedI", "WinScrolled", "VimResized", "WinResized", "ModeChanged", "WinEnter", "WinClosed", "ColorScheme" }, { group = group, callback = M.refresh })
  vim.api.nvim_create_autocmd("VimLeavePre", { group = group, callback = function() emit({}, true) end })
  vim.api.nvim_create_autocmd("BufWipeout", { group = group, callback = function(args) state.buffers[args.buf] = nil; state.image_buffers[args.buf] = nil end })
  vim.api.nvim_create_user_command("LumenImage", function(args)
    if not image_extension(args.args) then vim.notify("Lumen: choose PNG, JPEG or WebP", vim.log.levels.WARN); return end
    vim.cmd("edit " .. vim.fn.fnameescape(args.args))
  end, { nargs = 1, complete = "file", force = true })
  vim.api.nvim_create_user_command("LumenInlineRows", function(args)
    local rows = tonumber(args.args)
    if not rows or rows < 1 or rows > 8 or rows % 1 ~= 0 then vim.notify("Lumen: inline rows must be 1..8", vim.log.levels.WARN); return end
    options.inline_rows = rows; state.buffers = {}; M.refresh()
  end, { nargs = 1, force = true })
  vim.api.nvim_create_user_command("LumenToggle", function() if state.enabled then M.disable() else state.enabled = true; M.refresh() end end, { force = true })
  vim.api.nvim_create_user_command("LumenRefresh", function()
    for buf in pairs(state.buffers) do if vim.api.nvim_buf_is_valid(buf) then vim.api.nvim_buf_clear_namespace(buf, ns, 0, -1) end end
    state.buffers = {}; M.refresh()
  end, { force = true })
  M.refresh()
  return M
end

return M
