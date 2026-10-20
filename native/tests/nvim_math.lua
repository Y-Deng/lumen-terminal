-- Run with the bundled real nvim --headless -u NONE -n -i NONE -l this-file.
local plugin = dofile("native/integrations/nvim/lumen.lua")
local blocks = plugin.scan_lines({"$$\\frac{a+b}{c}$$", "```tex", "$$not rendered$$", "```",
  "$$", "x^2 + y^2", "$$", "\\[", "\\int_0^1 x dx", "\\]", "![not native](secret.png)"})
assert(#blocks == 4 and blocks[4].kind == "image" and blocks[4].path == "secret.png")
assert(blocks[1].source == "\\frac{a+b}{c}")
assert(blocks[2].first == 5 and blocks[2].last == 7)
assert(blocks[3].source == "\\int_0^1 x dx")
assert(#plugin.scan_lines({"$$" .. string.rep("x", 4097) .. "$$"}) == 0)
local inline = plugin.scan_lines({"中文 $x^2$ 和 \\(\\alpha+\\beta\\) end"})
assert(#inline == 2 and inline[1].inline and inline[1].start_col == 8)
assert(inline[1].source == "x^2" and inline[2].source == "\\alpha+\\beta")
assert(#plugin.scan_lines({"price $5 and $10; `code $x$` \\$escaped$", "``double ` $x$``"}) == 0)
assert(#plugin.scan_lines({"$x$ plus $y$"}) == 2)
assert(#plugin.scan_lines({"$2+2=4$"}) == 1)
assert(#plugin.scan_lines({"$ x $", "$$x$$ trailing", "\\(unclosed"}) == 0)
assert(#plugin.scan_lines({"$$", "unclosed"}) == 0)
assert(not plugin.expanded_math("x^2"))
assert(plugin.expanded_math("\\frac{a}{b}"))
assert(plugin.expanded_math("\\int_0^1 x dx"))
assert(not plugin.expanded_math("\\infty"))
assert(plugin.scan_lines({"![photo](<photos/中文 image.png>)"})[1].path == "photos/中文 image.png")
assert(#plugin.scan_lines({"```", "![photo](x.png)", "```"}) == 0)
for _, path in ipairs({ "https://host/x.png", "\\\\host\\share\\x.png", "file:///x.png", "x.svg", "C:/x.png" }) do
  assert(not dofile("native/integrations/nvim/media.lua").resolve(path, "."), path)
end
print("PASS: native math scanner, readable operators, image syntax and path restrictions")
local tex=plugin.scan_lines({
  '% $ignored$', '\\begin{verbatim}', '$ignored$', '\\end{verbatim}',
  '\\begin{equation*}', 'x^2 \\label{eq:x}', '\\end{equation*}',
  '\\begin{align}', 'a&=b\\\\', 'c&=d', '\\end{align}',
  '\\graphicspath{{photos/}}', '\\begin{figure}', '\\includegraphics[width=0.8\\linewidth,page=2]{plot}', '\\caption{Plot}', '\\end{figure}',
  '\\begin{tabular}{lc}', 'A & $x^2$ \\\\', '\\end{tabular}',
  'Text $y$ and \\(z\\) % $ignored$'
},'tex')
assert(#tex==6,vim.inspect(tex))
assert(not tex[1].source:find('label') and tex[2].source:find('aligned'))
assert(tex[3].path=='plot' and tex[3].page==2 and tex[3].tex_paths[2]=='photos/' and tex[3].edit_first==13 and tex[3].edit_last==16)
assert(tex[4].format=='table' and vim.json.decode(tex[4].source).rows[1][2]=='$x^2$')
assert(tex[5].inline and tex[6].inline)
print('PASS: TeX environments, comments/verbatim, graphicspath, includegraphics and bounded table scanner')
