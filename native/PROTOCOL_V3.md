# Neovim-owned rich layout (experimental v3)

The OSC 777 `lumen` base64 JSON envelope still uses `owner: "nvim"`, terminal
`cols`/`rows`, hex foreground/background, `items`, and `images`. Version 3 makes
**every** item (math included) reference a pre-rendered private `.lmp` cache ID
through its zero-based `image` index. The GUI never compiles v3 `source` text.
The cache root is the current PTY's `LUMEN_MEDIA_DIR`; URLs and arbitrary paths
are not accepted. v1/v2 remain legacy compatibility paths.

The bundled Lua plugin owns parsing, cursor-sensitive source visibility, render
requests, and extmarks. `lumen-media --math` accepts a bounded JSON request array
on stdin: `{source, foreground, compact, format?}`. `format` defaults to `math`;
`table` accepts a bounded JSON string with `align` (l/c/r) and `rows` (text cells,
optionally containing `$...$`). Text is quoted, not evaluated as Typst code.
Its `results` array returns
`{id,width,height}` or a per-item error. It runs without external file/package
access in its math World, with macro expansion disabled, and under process/time
limits. The helper is a separate process, not a claim of OS sandboxing.

Inline math uses `conceal=""` and `virt_text_pos="inline"`. Width is rounded up
to terminal cells from raster dimensions (current logical cell size 9×20), not
from source length. The buffer, changedtick and undo history are untouched.

Math items may carry `raster_scale` (0.125..1, v3/math only), the producer-chosen
logical pixels per raster pixel. The bundled plugin uses 2/3: an 18pt em rasterized
at 1.5 pixels/pt becomes an 18 logical-pixel em for every formula. The plugin
measures row/column reservations at that scale; extra rows add whitespace, not
font size. Typesetting style and space reservation are independent. Tables retain
scale 1. Omission preserves the legacy fit-to-box behavior. Display equations
may still shrink to fit their window width. Tall inline math beyond 8 rows retains
source with a diagnostic instead of being squeezed into a tiny font.

An inline item may carry `anchor = 0xF0000 + 128*n`, n in 0..479 (PUA-A).
Legacy BMP slots `0xE000 + 128*n`, n in 0..47, remain accepted. Its width is
1..128 and height 1..8. Virtual character `anchor+x` identifies image column x.
Slot/spacer foreground is the frame's Normal background color; ordinary
contrasting Nerd Font/private-use glyphs are never interpreted as image slots.
CursorLine may change a cell's background without invalidating its image slot.
The terminal derives placements from the *actual grid cells*, avoiding
`screenpos()`'s documented omission of conceal. Split copies can share assets.
Contiguous runs are clipped slices of one raster, preserving offsets under
wrap and horizontal scroll. Unregistered private-use characters are ordinary
text. This private protocol is **not** Kitty's Unicode placeholder protocol.

U+F8FF marks plugin-reserved virtual rows. Tall inline formulas may paint down
through these cells, never through prose, split borders or popups. Measured
images may bridge blank columns in wrapped tails only when bounded lookahead
finds a plugin-reserved row below; ordinary unreserved blanks remain off-limits.
Measured inline items may carry `baseline` (raster pixels) and `above` (reserved
rows above the anchor). The image's baseline aligns to the terminal text baseline
at 15 logical pixels within a 20-pixel row. Total above/below reservation is at
most eight rows. Above-row painting requires explicit U+F8FF cells; padding,
scroll clipping and resizing never re-center a baseline-aligned image.
The Neovim producer checks actual screen cells after redraw. With overlapping
wrapped prose or fragmented slots it relocates the complete image to owned
virtual rows after that buffer line and leaves a `[math]` reference inline.
Only geometry changes retry inline placement; cursor movement does not oscillate
the layout. Formulas wider than the narrowest visible owning window retain
source and a diagnostic. The native compositor still clips safely during
transient redraws, at viewport edges and beneath popups.
Cursor inside a source span exposes it, including in other windows of
the same buffer because persistent extmarks are buffer-local. Insert, command,
visual and popup states do not globally remove unrelated marks. Window conceal settings are
restored on disable. Oversize/failing formulas retain source.
The bundled runtime disables tex.vim's competing Unicode conceal rules, while
retaining syntax colors and our extmark conceal slots. Editing/failure/disabled
preview shows literal TeX, not a second Unicode math representation. Existing
isolated profiles receive this process-local policy through bootstrap, without
overwriting configuration files; changing or reloading syntax re-applies it.

An item may have `clips`, at most 128 terminal-cell rectangles
`{row,col,width,height}`. Each positive-size rectangle must fit the frame.
The GUI intersects them with the existing placement/pane clip without rescaling
the asset. An empty list hides the item; an omitted field keeps legacy clipping.
Neovim computes visible rectangles from current-tab windows, borders, z-index
and popup-menu occlusion. This also handles Snacks Zen floating document windows.
Absolute items use their own window clips; shared inline slots use the union of
their visible window regions, still intersected with each grid-derived placement.

Limits: 256 frame items/assets, 6 MiB envelope, 128 MiB decoded worker cache;
the plugin render cache has 384 entries and rendering batches contain at most 24.
Completed batches schedule remaining visible requests; failures do not consume
the success budget. One grid scan locates all active slots. Render errors retain
source and produce buffer-local diagnostics, accessible with `:LumenErrors`.
Explicit top-level `\tag{...}` and `\tag*{...}` are rendered beside the equation;
this does not provide document-wide automatic numbering or cross references.
Resource IDs are per-session, bounded and cleaned on normal Neovim exit; the
PTY-owned temp directory also bounds the lifetime of interrupted requests.

Future integrations can provide their own pre-rendered assets and extmarks, but
existing third-party plugins are not automatically compatible with this API.
