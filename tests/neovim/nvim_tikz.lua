-- Real Neovim, pdflatex and the bundled PDF decoder with captured headless UI frames.
local frames = {}
vim.api.nvim_ui_send = function(data)
  local payload = data:match("777;lumen;(.-)\7")
  if not payload then return end
  local ok, decoded = pcall(vim.json.decode, vim.base64.decode(payload))
  if ok and decoded.items then frames[#frames + 1] = decoded end
end
vim.env.TERM_PROGRAM = "LumenIced"
vim.env.LUMEN_MEDIA_DIR = assert(vim.uv.fs_mkdtemp(vim.fn.tempname().."-XXXXXX"))
vim.o.columns, vim.o.lines, vim.o.laststatus = 100, 36, 0
local buf = vim.api.nvim_get_current_buf()
vim.api.nvim_buf_set_name(buf, vim.fs.joinpath(vim.env.LUMEN_MEDIA_DIR, "figure.md"))
vim.bo.filetype = "markdown"
local lines = { "Hello", "~~~tikz", "\\fill[red] (0,0) rectangle (2,1);", "~~~", "", "After" }
vim.api.nvim_buf_set_lines(buf, 0, -1, false, lines)
vim.api.nvim_win_set_cursor(0, { 1, 0 })
local plugin = dofile("integrations/nvim/lumen.lua")
plugin.install_image_reader()
plugin.setup({ image_rows = 5 })
local function images()
  return vim.tbl_filter(function(item) return item.kind == "image" end, (frames[#frames] or {}).items or {})
end
local function count(n)
  plugin.refresh()
  assert(vim.wait(19000, function() return #images() == n end, 50), vim.inspect(vim.diagnostic.get(buf)))
end
local tick = vim.api.nvim_buf_get_changedtick(buf)
vim.wait(250)
count(0)
-- The Rune reader reserves an empty IPC directory before the first preview.
-- No TikZ or decoder files may exist before this buffer opts in.
for name,kind in vim.fs.dir(vim.env.LUMEN_MEDIA_DIR) do
  assert(name=="rune-reader" and kind=="directory",name)
  assert(vim.uv.fs_scandir_next(assert(vim.uv.fs_scandir(vim.fs.joinpath(vim.env.LUMEN_MEDIA_DIR,name))))==nil)
end
vim.cmd.LumenTikzEnable()
count(1)
assert(vim.uv.fs_stat(vim.fs.joinpath(vim.env.LUMEN_MEDIA_DIR, frames[#frames].images[images()[1].image + 1])))
vim.api.nvim_win_set_cursor(0, { 3, 0 })
count(0)
vim.api.nvim_win_set_cursor(0, { 1, 0 })
count(1)
assert(vim.api.nvim_buf_get_changedtick(buf) == tick and vim.deep_equal(lines, vim.api.nvim_buf_get_lines(buf, 0, -1, false)))
vim.api.nvim_buf_set_lines(buf, 2, 3, false, { "\\undefinedLumenTikzCommand" })
count(0)
assert(vim.wait(15000, function()
  return vim.iter(vim.diagnostic.get(buf)):any(function(d) return d.message:find("TikZ 编译失败", 1, true) end)
end, 50), "Expected diagnostic without replacing source")

-- A diagram's closing line can be outside a narrow terminal viewport.
local tex = { "\\usetikzlibrary{decorations.pathmorphing}", "", "\\begin{tikzpicture}",
  "\\draw[decorate, decoration=snake] (0,0) -- (3,0);",
  "\\draw[decorate, decoration=coil] (0,0.5) -- (3,0.5);" }
for _ = 1, vim.api.nvim_win_get_height(0) + 1 do tex[#tex + 1] = "% long diagram source" end
tex[#tex + 1] = "\\end{tikzpicture}"
vim.api.nvim_buf_set_name(buf, vim.fs.joinpath(vim.env.LUMEN_MEDIA_DIR, "long-figure.tex"))
vim.bo[buf].filetype = "tex"
vim.api.nvim_buf_set_lines(buf, 0, -1, false, tex)
vim.api.nvim_win_set_cursor(0, { 1, 0 })
vim.cmd("normal! zt")
vim.cmd.redraw()
assert(vim.fn.screenpos(0, 3, 1).row > 0 and vim.fn.screenpos(0, #tex, 1).row == 0,
  "Expected visible opening and offscreen closing lines")
count(1)
local long_image = images()[1]
assert(long_image.row == vim.fn.screenpos(0, 3, 1).row - 1
  and long_image.content_rows == long_image.height
  and long_image.row + long_image.height == vim.api.nvim_win_get_height(0),
  "Long TikZ must fit the remaining visible rows at its opening")
vim.api.nvim_win_set_cursor(0, { 4, 0 })
count(0)
vim.api.nvim_win_set_cursor(0, { 1, 0 })
count(1)
assert(vim.deep_equal(tex, vim.api.nvim_buf_get_lines(buf, 0, -1, false)))

local project = vim.fn.tempname()
local sections = vim.fs.joinpath(project, "sections")
vim.fn.mkdir(sections, "p")
assert(vim.fn.writefile({}, vim.fs.joinpath(project, ".lumen-root")) == 0)
local preamble = vim.fs.joinpath(project, "macros.tex")
assert(vim.fn.writefile({ "\\newcommand{\\LumenTestMacro}{first}" }, preamble) == 0)
vim.api.nvim_buf_set_name(buf, vim.fs.joinpath(sections, "diagram.tex"))
local diagram = { "Before", "\\begin{tikzpicture}", "\\node {\\LumenTestMacro};", "\\end{tikzpicture}", "After" }
vim.api.nvim_buf_set_lines(buf, 0, -1, false, diagram)
vim.api.nvim_win_set_cursor(0, { 1, 0 })
vim.cmd("LumenTikzPreamble macros.tex")
count(1)
local frame = frames[#frames]
local original_image = frame.images[images()[1].image + 1]
assert(vim.fn.writefile({ "\\newcommand{\\LumenTestMacro}{revised text}" }, preamble) == 0)
vim.api.nvim_exec_autocmds("BufWritePost", { buffer = buf })
assert(vim.wait(16000, function()
  local item = images()[1]
  return item and frames[#frames].images[item.image + 1] ~= original_image
end, 25), "The edited project preamble must invalidate the correct TikZ render")
assert(vim.deep_equal(diagram, vim.api.nvim_buf_get_lines(buf, 0, -1, false)))
vim.cmd("LumenTikzPreamble!")
count(0)
vim.api.nvim_exec_autocmds("VimLeavePre", {})
assert(vim.wait(2000, function()
  return vim.uv.fs_scandir_next(assert(vim.uv.fs_scandir(vim.env.LUMEN_MEDIA_DIR))) == nil
end, 25), "Preview cache leaked")
print("PASS: Markdown and long TeX TikZ, cursor reveal, project preamble changes, syntax errors and cache cleanup")
