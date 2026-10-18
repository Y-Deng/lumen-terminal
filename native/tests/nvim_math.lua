-- Run with the bundled real nvim --headless -u NONE -n -i NONE -l this-file.
local plugin = dofile("native/integrations/nvim/lumen.lua")
local blocks = plugin.scan_lines({"$$\\frac{a+b}{c}$$", "```tex", "$$not rendered$$", "```",
  "$$", "x^2 + y^2", "$$", "\\[", "\\int_0^1 x dx", "\\]", "![not native](secret.png)"})
assert(#blocks == 3)
assert(blocks[1].source == "\\frac{a+b}{c}")
assert(blocks[2].first == 5 and blocks[2].last == 7)
assert(blocks[3].source == "\\int_0^1 x dx")
assert(#plugin.scan_lines({"$$" .. string.rep("x", 4097) .. "$$"}) == 0)
assert(#plugin.scan_lines({"Inline $x$ is still editable"}) == 0)
assert(#plugin.scan_lines({"$$", "unclosed"}) == 0)
print("PASS: native math scanner, fences, limits, and no file image loading")
