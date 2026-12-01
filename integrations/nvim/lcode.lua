-- Explicit selection -> a local lcode draft. Never submits or saves the buffer.
local M = {}
local uv = vim.uv
local MAX_BYTES = 64 * 1024
local function canonical(path)
  local real = uv.fs_realpath(path)
  if not real then return nil end
  real = real:gsub("\\", "/")
  if #real > 1 and not real:match("^%a:/$") then real = real:gsub("/$", "") end
  return vim.fn.has("win32") == 1 and real:lower() or real
end
local function read_json(path, max)
  local info = uv.fs_lstat(path)
  if not info or info.type ~= "file" or info.size > (max or 4096) then return nil end
  local fd = uv.fs_open(path, "r", 0)
  if not fd then return nil end
  local data = uv.fs_read(fd, info.size, 0); uv.fs_close(fd)
  local ok, value = pcall(vim.json.decode, data or "")
  return ok and type(value) == "table" and value or nil
end
local function position(buf, value)
  local line = vim.api.nvim_buf_get_lines(buf, value[2] - 1, value[2], false)[1] or ""
  local col = math.min(math.max(value[3], 1), #line + 1)
  -- getregionpos returns the last byte of the ending character, not its first.
  local character = col > #line and vim.fn.strchars(line) or vim.fn.charidx(line, col - 1, true)
  return { line = value[2], byteColumn = col, column = character + 1, offset = value[4] or 0 }
end
function M.capture(mode, first, last)
  local buf = vim.api.nvim_get_current_buf()
  local file = vim.api.nvim_buf_get_name(buf)
  if file == "" or vim.bo[buf].buftype ~= "" then error("请先打开一个有文件名的普通文本缓冲区") end
  local kind = mode or vim.fn.mode()
  if kind ~= "v" and kind ~= "V" and kind ~= "\22" then
    kind = "V"; first = vim.fn.getpos("."); last = first
  end
  first = first or vim.fn.getpos("v"); last = last or vim.fn.getpos(".")
  local options = { type = kind, exclusive = vim.o.selection == "exclusive" }
  local lines = vim.fn.getregion(first, last, options)
  local points = vim.fn.getregionpos(first, last, options)
  local ranges = {}
  if #points == 0 then error("没有可发送的选区") end
  if kind == "\22" then
    for i, pair in ipairs(points) do ranges[#ranges + 1] = { start = position(buf, pair[1]), ["end"] = position(buf, pair[2]), text = lines[i] } end
  else
    ranges[1] = { start = position(buf, points[1][1]), ["end"] = position(buf, points[#points][2]), text = table.concat(lines, "\n") }
  end
  if #table.concat(lines, "\n") > MAX_BYTES then error("选区超过 64 KiB，请缩小选区") end
  local cwd = canonical(vim.fn.getcwd())
  if not cwd then error("当前工作目录不存在") end
  return { v = 1, cwd = cwd, file = vim.fs.normalize(file), filetype = vim.bo[buf].filetype,
    modified = vim.bo[buf].modified, selection = kind == "v" and "character" or kind == "V" and "line" or "block", ranges = ranges }
end
function M.targets(cwd, media)
  media = media or vim.env.LUMEN_MEDIA_DIR
  if not media then return {} end
  local parent = vim.fs.dirname(media)
  local scan = uv.fs_scandir(parent)
  if not scan then return {} end
  local found, count = {}, 0
  while count < 4096 do
    local name, kind = uv.fs_scandir_next(scan)
    if not name then break end
    if kind == "directory" and name:match("^lumen%-preview%-") then
      -- The OS temp directory can contain tens of thousands of unrelated files.
      -- Bound candidate inspection, not entries before the first Lumen directory.
      count = count + 1
      local root = vim.fs.joinpath(parent, name)
      local value = read_json(vim.fs.joinpath(root, "lcode-editor.json"))
      if value and value.v == 1 and type(value.id) == "string" and value.id:match("^[a-f0-9]+$") and #value.id == 32
        and value.inbox == "lcode-editor-" .. value.id and value.cwd == cwd
        and type(value.updatedAt) == "number" and math.abs(os.time() * 1000 - value.updatedAt) < 10000
        and type(value.pid) == "number" and value.pid > 0 and type(value.title) == "string" then
        local ok, alive, process_error = pcall(uv.kill, value.pid, 0)
        -- EPERM means the process cannot be signalled, not that it is absent.
        -- The fresh heartbeat, private inbox nonce and acknowledgement still apply.
        local permission_denied = type(process_error) == "string" and process_error:match("^EPERM:")
        local inbox = vim.fs.joinpath(root, value.inbox)
        local info = uv.fs_lstat(inbox)
        if ok and (alive ~= nil or permission_denied) and info and info.type == "directory" then
          value.path = inbox; found[#found + 1] = value
        end
      end
    end
  end
  table.sort(found, function(a, b) return a.pid < b.pid or (a.pid == b.pid and a.id < b.id) end)
  return found
end
function M.deliver(context, target, callback)
  callback = callback or function(ok, err)
    vim.notify(ok and "已加入 lcode 输入框（尚未发送）；切换窗格后可继续输入" or ("Lcode: " .. tostring(err)), ok and vim.log.levels.INFO or vim.log.levels.WARN)
  end
  if not target.ready then callback(false, "请先关闭目标 lcode 的弹窗，并切回普通输入模式"); return end
  local value = vim.deepcopy(context)
  value.id = vim.fn.sha256(tostring(uv.hrtime()) .. ":" .. vim.fn.getpid() .. ":" .. target.id):sub(1, 32)
  value.target = target.id; value.createdAt = os.time() * 1000
  local bytes = vim.json.encode(value)
  if #bytes > 256 * 1024 then callback(false, "选区信息过大，请缩小选区"); return end
  local file = vim.fs.joinpath(target.path, value.id .. ".json")
  local temp = file .. ".tmp"
  local fd, err = uv.fs_open(temp, "wx", 384)
  if not fd then callback(false, err); return end
  local written, write_error = uv.fs_write(fd, bytes, 0); uv.fs_close(fd)
  if written ~= #bytes then uv.fs_unlink(temp); callback(false, write_error or "选区写入不完整"); return end
  local renamed, rename_error = uv.fs_rename(temp, file)
  if not renamed then uv.fs_unlink(temp); callback(false, rename_error); return end
  local deadline = uv.hrtime() + 5e9
  local ack_file = vim.fs.joinpath(target.path, value.id .. ".ack.json")
  local function poll()
    local ack = read_json(ack_file)
    if ack and ack.id == value.id then
      uv.fs_unlink(ack_file); callback(ack.ok == true, ack.error); return
    end
    if uv.hrtime() >= deadline then
      uv.fs_unlink(file)
      callback(false, "确认超时，请检查 lcode 输入框；未自动重试或发送")
      return
    end
    vim.defer_fn(poll, 100)
  end
  vim.defer_fn(poll, 100)
end
function M.send(mode, first, last)
  local ok, context = pcall(M.capture, mode, first, last)
  if not ok then vim.notify(tostring(context), vim.log.levels.WARN); return end
  local targets = M.targets(context.cwd)
  if #targets == 0 then vim.notify("当前目录没有可用的 lcode。请在同一目录打开新版 lcode；可用 :pwd 查看 Neovim 目录。", vim.log.levels.WARN); return end
  if #targets == 1 then M.deliver(context, targets[1]); return end
  vim.ui.select(targets, { prompt = "发送到哪个 lcode 输入框？", format_item = function(t)
    return string.format("%s  [PID %d]%s", t.title, t.pid, t.ready and "" or "（输入暂不可用）")
  end }, function(target) if target then M.deliver(context, target) end end)
end
function M.setup()
  if vim.env.TERM_PROGRAM ~= "LumenIced" then return end
  vim.api.nvim_create_user_command("LcodeSend", function(args)
    if args.range > 0 then
      local buf = vim.api.nvim_get_current_buf()
      M.send("V", { buf, args.line1, 1, 0 }, { buf, args.line2, 1, 0 })
    else M.send("n") end
  end, { range = true, desc = "Append selection/current line to the same-directory lcode draft" })
  for _, mode in ipairs({ "n", "x" }) do
    if vim.fn.maparg("<leader>coc", mode) == "" then
      vim.keymap.set(mode, "<leader>coc", function() M.send() end, { desc = "Lcode: add context (do not submit)" })
    end
  end
end
M.canonical = canonical
return M
