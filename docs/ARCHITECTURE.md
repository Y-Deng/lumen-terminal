# Lumen Rune and the shared terminal

See [the alpha.17 architecture and audit](../ARCHITECTURE.md) for the plugin host,
current packaging boundaries and migration from alpha.16. This page describes
the underlying workspaces and historical porting checks.

Rune is the only maintained frontend. Root npm scripts prepare the pinned Rune
source and use the independent Rust 1.99.1 workspace in `apps/lumen-rune`.
The root Rust 1.91.1 workspace contains only shared crates. `npm run check` verifies
the dependency direction and rejects Iced packages in either active lockfile.
[Deprecated Iced](../apps/lumen-desktop/README.md) is isolated for manual regression.
Historical `LumenIced` and `lumen-iced` settings and protocol identifiers remain
readable so existing shell and editor profiles keep working.

## Source ownership

```text
Cargo.toml / Cargo.lock          four shared crates
apps/lumen-rune/                 primary GUI, vector previews, lumen-preview, Cargo.lock
apps/lumen-desktop/              deprecated Iced source, isolated Cargo.lock
crates/lumen-protocol/           lightweight display/control contracts (no OS/GPU)
crates/lumen-core/               VT grid, Kitty/SIXEL, animation, anchors, layout
crates/lumen-media/              math rasterization, images/GIF, cache, decoder
crates/lumen-platform/           OS boundary and bundled tool launchers
  src/windows/                  ConPTY, Job Objects, Windows PDF, process probes
  src/linux/                    Linux session ownership/pidfd and Poppler PDF
  src/poppler.rs                Linux PDF raster pipeline
  src/macos/                    Darwin session signaling, Quartz PDF and decoder memory monitoring
  src/unix/                     POSIX shell, session leader ownership and resource limits
integrations/nvim/              one Lua preview implementation for all systems
integrations/display-metrics.json single logical-cell/baseline/raster-density source
integrations/opencode/          pinned upstream TUI rich-block adapter
integrations/yazi/              shared Yazi configuration with OS opener rules
tests/neovim/                   shared editor regression fixtures
platforms/{windows,linux,macos}/ platform build/package/test instructions
tools/                         shared architecture/integrity/backup tools
assets/                        shared first-party application assets
```

The local ignored `native/target` directory may still contain old build caches.
It is not source and is not required in a fresh clone. Default builds now use
the root `target/` directory.

### Looking up a file from Windows 0.8.1

| Former path | Active location |
| --- | --- |
| `native/Cargo.toml`, `native/Cargo.lock` | Root workspace manifest and lock; each member declares its own direct dependencies |
| `native/src/{app,widget,input,main}.rs` | `apps/lumen-desktop/src/` |
| `native/src/{core,graphics,anchors,formula,layout}.rs` | `crates/lumen-core/src/` |
| `native/src/{math,media}.rs` | `crates/lumen-media/src/` |
| `native/src/backend.rs` | `crates/lumen-platform/src/session.rs` and the OS adapters |
| `native/PROTOCOL_V3.md` | [Neovim rich layout protocol](PROTOCOL_V3.md) |
| `native/integrations/nvim/`, `native/examples/` | Root `integrations/nvim/` and `examples/` |
| Rust and Lua files in `native/tests/` | Owned by their respective Rust crates or by `tests/neovim/` |
| `src/`, `src-tauri/`, Tauri frontend/tooling | `deprecated-tauri` branch. The active ConPTY adapter lives in `crates/lumen-platform/src/windows/` |

The `macos-dev-base-2026-12-01` tag retains `legacy/tauri` and `legacy/opencode-api`
as they were archived at the handoff checkpoint.

## Dependency direction

```mermaid
flowchart TD
  Rune[apps/lumen-rune] --> Core[lumen-core]
  Rune --> Media[lumen-media]
  Rune --> Platform[lumen-platform]
  Core --> Media
  Media --> Platform
  Platform --> Windows[windows]
  Platform --> Linux[linux]
  Platform --> Mac[macos]
  Core --> Protocol[lumen-protocol]
  Media --> Protocol
  Platform --> Protocol
```

`lumen-platform` never imports core/media/application code. It returns ordinary
bytes, image buffers, PTY events and errors. `lumen-media` converts OS PDF pages
to the bounded cache format; it owns Typst/MiTeX and the disposable decoder.
`lumen-core` implements protocol/model logic once and can be tested without
Rune, Iced, wgpu, a window, Neovim or a live PTY. It may call the shared media service;
its normal dependency graph has no GUI or GPU crates.

Shared images contain immutable RGBA bytes and a stable identity, not an Iced
texture handle. Each desktop terminal view creates/reuses its own handles and
prunes them when the model releases the source. Animation frames keep identity
between positions; changing pixels creates a new identity. This preserves the
image-cache lifecycle while allowing another frontend later.

## Display and application boundaries

`integrations/display-metrics.json` is the package contract, not a user font
settings file. `lumen-protocol/build.rs` derives Rust constants from it; the Lua
adapter reads it relative to its source, and the OpenCode build embeds the same
JSON. Logical cells and baselines stay independent of image sampling density
and the window/DPI transform. Fonts remain in the existing user settings.

The `PresentationControl` OSC message independently negotiates shortcut capture
and pixel reporting density. `lumen-core/presentation.rs` normalizes old OpenCode
markers for retained packages; the VT core does not select geometry by product
name. Stop, terminal reset and leaving the alternate screen restore defaults.

Neovim still owns parsing, extmarks, source expansion and row reservations.
`Formulas::placements` resolves anchors in the actual terminal grid, and
`Placement::geometry` in `preview_layout.rs` determines the final image/background/clip
rectangles. The frontend can draw those rectangles without redoing formula
baseline, viewer pan or viewport layout. The private v3 protocol and its screen
observer are retained; this is **not** a Neovim RPC/UI migration or a claim that
all possible layout races have been eliminated.

V1/V2 inline decoding/typesetting lives in `formula/legacy.rs`; compatibility is
retained. Core still depends on media for private asset loading and legacy
rendering. Do not describe it as free of Typst dependencies.

Lcode continues to use the upstream TUI. `tools/opencode/patches.mjs` names
presentation, lifecycle, service and build patches separately. Preparation
validates the full plan before writing; `--check` does not mutate the upstream
tree. The exact upstream version remains pinned. Public code-block plugin hooks
alone do not replace the paragraph/table renderer. Build provenance includes
the imported patch modules and shared metrics, not just the entry script.

`lumen-inline.ts` uses the upstream Markdown inline parser and native text width
measurement. Prose remains styled terminal glyphs; only formulas are rasterized
by `lumen-rich` with the same measured ink bounds/baseline as Neovim. The adapter
reserves whole terminal rows for tall ink, positions prose on that baseline and
pads math images to exact cell dimensions. Lists/quotes retain native containers;
display math, tables and standalone images retain the existing block renderer.
This is presentation code in the bundled TUI, not a separate chat client. Reflow
is owned by OpenTUI; the terminal only displays glyphs and Kitty placements.

Kitty and SIXEL keep separate scrolling/erase semantics. Sharing resource and
draw contracts does not mean treating the protocols' lifetimes as identical.

The tool-launcher binaries `lumen-nvim` and `lumen-yazi` live in the platform
package. They retain one argument/configuration implementation, select executable
suffixes and state locations through the platform API, and never fall back to a
host Neovim profile. Runtime packages retain `bin/nvim[.exe]`, `bin/yazi[.exe]`
and `bin/lumen-media[.exe]`, so Lua does not need separate platform forks.

## Where to make changes

| Change | Location |
| --- | --- |
| Terminal escape parsing, image scrolling, animation | `crates/lumen-core` |
| Neovim inline placement/line height | `integrations/nvim` and shared Lua tests |
| Formula rasterization/cache serialization | `crates/lumen-media` |
| Shell startup, OS process cleanup, PDF API | `crates/lumen-platform/src/<os>` |
| Rune input, vector drawing, layout and macOS probe | `apps/lumen-rune/src` |
| Runtime downloads, bundle layout, installer/signing | `platforms/<os>` |

Use Cargo `target.'cfg(...)'.dependencies` for OS libraries.
Windows APIs and libc are conditional dependencies. There is no runtime GUI
framework switch and no Tauri dependency in the active workspace.

## Branch and verification policy

Start new platform features on short-lived branches from `origin/main`.
The Windows release tags and historical Linux branch provide recovery points
and document the origins of the platform adapters.

`.github/workflows/ci.yml` defines Rune build/test and shared build/test/Clippy jobs on Windows, Linux and
macOS. A defined job is not a completed run, and unit tests are not GUI evidence.
Windows has the full GUI suite. macOS has a packaged-app smoke test using its
own shell commands, two PDF screenshots, Neovim formulas and a split Yazi pane.
Linux still needs desktop automation. See STATUS/EVIDENCE for actual results.

The macOS bundle keeps its GUI under Contents/MacOS and isolated tools under
Contents/Resources/lumen. The PTY guard keeps the session leader waitable during
cleanup. Darwin signals session members using Mach task audit tokens. Developer
ID signing, notarization, Intel and physical IME validation remain open. Linux has
imported PTY/PDF/package code, but its historical WSL results do not validate
this combination with the newer Windows core.

References: [Cargo target dependencies](https://doc.rust-lang.org/cargo/reference/specifying-dependencies.html#platform-specific-dependencies)
and [GitHub matrix jobs](https://docs.github.com/en/actions/how-tos/write-workflows/choose-what-workflows-do/run-job-variations).
