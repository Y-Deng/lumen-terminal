# Iced native 0.3.0 — Windows inline math and image geometry

Development branch: `iced-native`, parent `77fbacaeb03c4844230a2745478dde5abc171c27`.
Stable `main` remains `92188fb7cfb1375719366f198404fbf2f6e0dfdf` and annotated
`v0.10.0` remains `6e1c6d997beafb6bd5dc3ee53542addc382d207c`. The private GitHub
repository, both references, and previous portable hashes were checked before publication.
No stable Tauri code, stable binaries, old native package or user Desktop config was modified.

## Changes

- Neovim `$...$` / `\(...\)` math is native, bounded to its source span and one visual
  line. UTF-8 byte columns are converted through Neovim screen positions; code spans,
  fences, currency pairs, wrapping and partial clipping are handled conservatively.
  Cursor-inside, insert/command/visual mode, floating editor UI, resize and exit reveal
  source or invalidate overlays. Adjacent prose never moves. Native text style uses
  full block bounds to avoid clipping fraction denominators on auto-height Typst pages.
- Image resize uses the pinned Alacritty reflow on a private grid copy. Invisible
  marker hyperlinks never reach the real grid or mutate user text/links. Main and
  alternate screen positions remain separate, including resize while an editor is active.
  Static Kitty and SIXEL placements survive pane splits, zoom and float/dock without
  retransmission. Alternate-screen image pixels outside a smaller viewport are clipped
  rather than deleted. Partial rectangle erase retains uncovered slices without scaling.
- Anonymous Kitty IDs no longer overwrite explicitly numbered images; SIXEL replacement
  no longer deletes Kitty placements that happen to share the same anchor.
- A native-only Neovim launcher copies the supplied personal LazyVim configuration into
  a versioned Lumen-owned profile. All XDG state and caches are isolated; inherited
  VIMINIT/NVIM/Lua settings cannot silently select a host profile. Missing core resources
  fail closed. Existing edits in the owned profile are preserved on subsequent launches.
- 34 exact plugin revisions from the supplied lock are bundled offline, with archive
  SHA-256 pins, upstream code and licenses. Desktop `.omo`, `.codegraph`, histories and
  backup folders were not imported. No plugin download/update occurs on first launch.

## Windows configuration adaptations

Personal keymaps, indentation preferences, theme, completion and OpenCode integration
configuration are retained. Clipboard uses bundled win32yank. The hardcoded Linux
`clangd-18` setup is removed; missing language servers do not auto-install. Blink uses
its Lua fuzzy implementation. Automatic Mason registry updates and Tree-sitter parser
installs are off; external tools/parsers remain optional manual setup.

The supplied image.nvim configuration invokes ImageMagick's `convert`, which is not
the Windows `convert.exe` disk tool. image.nvim/PDF conversion and math-conceal are
disabled in this profile to avoid missing external tools and competing overlays.
Use bundled Yazi for image browsing; native math does not require either plugin.
Linux Zathura settings are retained as an unloaded optional source module.

## Verification

Windows x64, Rust 1.91.1, Neovim 0.12.6, Iced 0.14, wgpu. Locked Cargo dependency graph.

- 45 Rust tests (43 terminal/math/layout, 2 launcher), including fraction denominator
  pixels, text reflow round trip, clipped image restore, alternate/main separation,
  partial erasure, animation/scroll regressions and fail-closed profile startup.
- Clippy all-targets with `-D warnings`, Lua scanner tests and isolated LazyVim startup
  tests passed. The headless LazyVim test explicitly emits UIEnter to test deferred
  personal keymaps; actual editor rendering is separately covered by real-PTY tests.
- 40 acceptance checks passed on the final portable EXE using real ConPTY processes
  and Iced/wgpu screenshots. Covers Yazi PNG/JPEG, Neovim display and inline math,
  inner/outer splits, cursor editing, zoom, float/dock, scrolling, image cleanup,
  Kitty animation, process-tree cleanup and layout restoration.
- Screenshots were inspected, including the complete inline fraction, adjacent Chinese
  text, Neovim split geometry and the floated Kitty/SIXEL pair. Evidence is packaged
  under `test-evidence`; `manifest.json` covers every portable payload file.

Native EXE SHA-256: `593926e51f58d0f7b03f5ea75ee65e901b201dbc4e3a82a7035bc7745e377c94`.
Native source fingerprint: `e07830a328204ec0332dd7a08a7e076f96538f665a8153ee4da852bcdfb2bf0e`.
Portable ZIP SHA-256: `35b3310e3fa116a2e09da3797bd2717bf8774b5a1c681eb3b88e07ec194ed6c2`.
Unchanged stable ZIP: `c21aa58bded80b1dc73795349fdfcc317856cb5a3712a8015ee26301aa74a32e`.
Unchanged native 0.2 ZIP: `7494747d21f55f3ca11c94c00b37a42163b83333b53dcd5893813792ffe409bd`.

## Boundaries

This is still a native preview, not full Kitty/SIXEL or arbitrary LaTeX compatibility.
Inline math preserves source width and fits one cell row, so fractions are small;
wrapped/partially visible source remains editable text. Dropped primary-grid anchors
cannot be reconstructed once their text is discarded. Full Kitty indexed formats,
transports/placeholders/cropping/negative layers/deletion selectors, SIXEL HLS/DECSDM,
video, full TUI mouse/keyboard protocols remain incomplete. Protocol reference:
[Kitty graphics specification](https://sw.kovidgoyal.net/kitty/graphics-protocol/).

Acceptance uses internal events and actual PTY bytes, not OS keyboard/IME automation.
Multi-DPI/GPU, Linux and macOS remain unvalidated. User-facing usage and isolated
profile paths are in `native/README.md` and the portable `开始使用.md`.
