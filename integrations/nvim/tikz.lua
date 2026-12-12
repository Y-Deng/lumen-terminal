-- Compile explicitly enabled diagrams, then hand the PDF to the local media decoder.
local M = {}
local cache, order, worker = {}, {}, nil
local preambles = {}
local uv = vim.uv
local MAX_SOURCE = 64 * 1024
local project = dofile(vim.fs.joinpath(vim.fs.dirname(debug.getinfo(1, "S").source:sub(2)), "project.lua"))

function M.libraries(text)
  local packages, seen = {}, {}
  for list in text:gmatch("\\usetikzlibrary%s*{([^{}]+)}") do
    for name in list:gmatch("[^,]+") do
      name = vim.trim(name)
      if #name <= 48 and name:match("^[%w_.-]+$") and not seen[name] and #packages < 32 then
        packages[#packages + 1] = name
        seen[name] = true
      end
    end
  end
  return table.concat(packages, ",")
end

local function discard(entry)
  if entry.directory and (vim.fn.delete(entry.directory, "rf") == 0 or not uv.fs_stat(entry.directory)) then
    entry.directory = nil
  end
end

function M.reset()
  if worker then pcall(worker.process.kill, worker.process, 15); worker = nil end
  for _, entry in pairs(cache) do discard(entry) end
  cache, order = {}, {}
end

local function read_preamble(root, entry)
  if not entry then return "" end
  local real = project.canonical(entry.path)
  if not real or not project.contains(root, real) then return nil, "TikZ 导言片段必须是工程内的文件" end
  local stat = uv.fs_stat(entry.path)
  if not stat or stat.type ~= "file" or stat.size > MAX_SOURCE then
    return nil, "TikZ 导言片段必须是 64 KiB 以内的普通文件"
  end
  local revision = table.concat({stat.size, stat.mtime.sec, stat.mtime.nsec, stat.ctime.sec, stat.ctime.nsec}, ":")
  if entry.revision == revision then return entry.text end
  local fd = uv.fs_open(entry.path, "r", 0)
  if not fd then return nil, "无法打开 TikZ 导言片段" end
  local text = uv.fs_read(fd, MAX_SOURCE + 1, 0)
  uv.fs_close(fd)
  if not text or #text > MAX_SOURCE or text:find("%z") then return nil, "无法读取 TikZ 导言片段" end
  entry.text = text:gsub("^\239\187\191", ""):gsub("\r\n", "\n")
  entry.revision = revision
  return entry.text
end

function M.preamble(root, name)
  if not root then return nil, "找不到当前工程目录" end
  if name == nil then return preambles[root] and preambles[root].path or "" end
  if name == "" then preambles[root] = nil; return "" end
  if #name > 4096 or name:find("%z") or name:match("^[/\\]") or name:match("^%a:") then
    return nil, "请使用相对于工程根目录的 TikZ 导言片段路径"
  end
  local path = uv.fs_realpath(vim.fs.joinpath(root, name))
  if not path then return nil, "TikZ 导言片段不存在" end
  local entry = {path = path}
  local _, err = read_preamble(root, entry)
  if err then return nil, err end
  preambles[root] = entry
  return path
end

function M.preview(body, libraries, root, refresh)
  if #body > MAX_SOURCE then return nil, "TikZ 图形超过 64 KiB" end
  if body:find("%z") then return nil, "TikZ 图形含无效字符" end
  local engine = vim.g.lumen_tikz_engine or "pdflatex"
  if type(engine) ~= "string" or vim.fn.executable(engine) ~= 1 then
    return nil, "TikZ 预览需要 TeX Live 或 MiKTeX 中的 pdflatex"
  end
  if not vim.env.LUMEN_MEDIA_DIR then return nil, "请在 Lumen 中打开 Neovim" end
  local preamble, err = read_preamble(root, root and preambles[root])
  if not preamble then return nil, err end
  local source = {
    "\\documentclass[tikz,border=2pt]{standalone}",
    libraries ~= "" and ("\\usetikzlibrary{" .. libraries .. "}") or "",
    preamble,
    "\\begin{document}", body, "\\end{document}",
  }
  local content = table.concat(source, "\n")
  local key = vim.fn.sha256(engine .. "\n" .. content)
  local entry = cache[key]
  if entry then return entry.pdf, entry.error end
  if worker then return nil end

  local dir = uv.fs_mkdtemp(vim.fs.joinpath(vim.env.LUMEN_MEDIA_DIR, "tikz-XXXXXX"))
  if not dir then return nil, "无法创建 TikZ 预览缓存" end
  local input = vim.fs.joinpath(dir, "diagram.tex")
  local wrote, code = pcall(vim.fn.writefile, vim.split(content, "\n", { plain = true }), input)
  entry = { directory = dir }
  cache[key] = entry
  order[#order + 1] = key
  if #order > 16 then
    local oldest = table.remove(order, 1)
    discard(cache[oldest]); cache[oldest] = nil
  end
  if not wrote or code ~= 0 then
    discard(entry)
    entry.error = "无法写入 TikZ 预览缓存"
    return nil, entry.error
  end
  local output = ""
  local function capture(_, data)
    if data and #output < 24576 then output = output .. data:sub(1, 24576 - #output) end
  end
  local started, process = pcall(vim.system, {
    engine, "-no-shell-escape", "-interaction=nonstopmode", "-halt-on-error", "-file-line-error", "diagram.tex",
  }, {
    cwd = dir, env = { openin_any = "p", openout_any = "p" }, timeout = 12000, text = true,
    stdout = capture, stderr = capture,
  }, function(result)
    vim.schedule(function()
      if not worker or worker.entry ~= entry then discard(entry); return end
      worker = nil
      local pdf = vim.fs.joinpath(dir, "diagram.pdf")
      if result.code == 0 and uv.fs_stat(pdf) then
        entry.pdf = pdf
      else
        local detail = output:match("[^\r\n]*%.tex:%d+:%s*([^\r\n]+)") or output:match("! ([^\r\n]+)")
        entry.error = "TikZ 编译失败: " .. (detail or (result.code == 124 and "超过 12 秒" or ("退出码 " .. result.code)))
        discard(entry)
      end
      refresh()
    end)
  end)
  if not started then
    discard(entry)
    entry.error = "无法启动 TikZ 编译器: " .. tostring(process)
    return nil, entry.error
  end
  worker = { entry = entry, process = process }
end

return M
