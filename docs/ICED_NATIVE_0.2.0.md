# Iced native 0.2.0 — Windows milestone (2026-10-18)

Development branch: `iced-native`; parent checkpoint `41744e2606735934c2689c42d4bad9713882d0ef`.
Stable `main` remains `92188fb7cfb1375719366f198404fbf2f6e0dfdf`;
the annotated `v0.10.0` object remains `6e1c6d997beafb6bd5dc3ee53542addc382d207c`.
Both were independently checked through GitHub before publishing this milestone.
No stable Tauri sources, bundled runtimes, stable tag or old portable release were modified.

## Delivered

- Isolated Neovim plugin emits bounded viewport math frames. Rust MiTeX + Typst +
  typst-render produces formula textures, composed by Iced/wgpu with explicit layers.
  Fractions, square roots, integrals, sums and matrices have rendered regression fixtures.
- Native fonts are embedded; their notices are included in `third-party/native-cargo/typst-assets-*`.
  The Typst World rejects external files/packages; macro expansion is disabled and input,
  nesting, raster size, caches and job queues are bounded. Rendering runs off the UI thread.
- Typing, resizing, leaving the alternate screen and process exit invalidate formula generations.
  Stale worker results cannot restore a previous overlay. Errors leave source text visible.
- A forwarding VT handler observes real linefeed, wrapping, scroll regions, reverse index,
  line insertion/deletion and erasure. Image slices crossing margins are clipped without
  rescaling; full main-screen scrolling retains image placement in history.
- Main and alternate screens have separate image stores. Editor/browser exit drops the
  alternate images and animation state while preserving the original main-screen images.
- Kitty adds zlib, explicit placement IDs and native frame animation: append/edit, alpha
  blend/replace, composition, frame deletion, loading/stopped/running states and finite loops.
- SIXEL replacement at the same anchor supports client-driven animated redraw. SIXEL does
  not have Kitty-style frame playback timing commands.
- Batched query replies now preserve request order. Previously intercepted DA responses
  could precede an earlier parser-produced DSR, disrupting the ConPTY startup handshake.

## Verification

Windows x64, Rust 1.91.1, Iced 0.14, wgpu. Locked dependency builds.

- 34 Rust unit tests passed, including malformed/oversized math, stale-generation rejection,
  clipped scrolling, alternate-screen restoration, zlib, frames, composition and response order.
- `cargo clippy --all-targets -- -D warnings` passed. The filesystem emitted a non-lint
  incremental-cache hard-link fallback warning; compilation used copies successfully.
- Bundled Neovim headless Lua scanner tests passed: code fences, multi-line math, limits,
  and no implicit document image-file loading.
- 30 real-PTY/wgpu acceptance checks passed on the final portable EXE. Includes nvim/yazi
  resolution, Yazi PNG/JPEG selection and float/dock, process-tree cleanup, saved layouts,
  formula editing/normal-mode refresh, native formula float/resize/scroll/exit, Kitty timed
  red-to-green animation, SIXEL repeated frames, image scrollback and erase cleanup.
- Screenshots visually inspected: four rendered math blocks, edited `a-b` fraction in a
  floating Neovim, Kitty green animation frame and images in scrollback.

Final EXE SHA-256:
`bde511508ff5f43a0b7045a348332c71b3786b53ef47e3425bd00fa702db9b62`

Native source-file fingerprint recorded by the packager and verification runner:
`bb30b223521052df4e41b22cbf0b0a0779d305f8baa7e94095a2d77b103b98cc`

The portable package contains the complete file hash manifest, rendered screenshots,
`test-evidence/result.json`, `verification.json` and command logs. The ZIP has a separate
SHA-256 sidecar. Sealing refuses failed/stale evidence or an already existing ZIP.

Stable ZIP rechecked unchanged:
`c21aa58bded80b1dc73795349fdfcc317856cb5a3712a8015ee26301aa74a32e`.

## Explicit limits

This is a preview, not full Kitty/SIXEL or full LaTeX compatibility. Formulas must be
standalone display blocks; inline math, arbitrary macros/packages and some less common
MiTeX commands are not supported. Unsupported content remains editable source.

Column-count changes invalidate pixel placements while preserving Kitty image data;
interactive TUIs redraw on resize. Exact static-image reflow, all Kitty placement/crop/
negative-z/transport/indexed-format/number-addressing features, SIXEL HLS/background/
DECSDM behavior, native video, full mouse and keyboard protocols remain follow-up work.
Partial erase is conservative. See `native/README.md` for practical usage and boundaries.

Acceptance uses app-internal events and real PTY bytes, not physical OS keyboard/IME
automation. Multiple DPI/GPU environments and Linux/macOS have not been validated.
