# Shared workspace architecture

The development workspace starts at Windows `iced-v0.8.1`, with selected OS
adapters imported from Linux commit `94e28369c5f63d67c2d2d75aa54665433ac21538`.
Version `0.9.0-dev.1` identifies a development refactor, not a new stable release.

## Source ownership

```text
Cargo.toml / Cargo.lock          one workspace, one dependency lock
apps/lumen-desktop/              Iced events, windows, widgets, GPU image cache
crates/lumen-core/               VT grid, Kitty/SIXEL, animation, anchors, layout
crates/lumen-media/              math rasterization, images/GIF, cache, decoder
crates/lumen-platform/           OS boundary and bundled tool launchers
  src/windows/                  ConPTY, Job Objects, Windows PDF, process probes
  src/linux/                    Linux session ownership/pidfd and Poppler PDF
  src/macos/                    Darwin session signaling, Quartz PDF and decoder memory monitoring
  src/unix/                     POSIX shell, session leader ownership and resource limits
integrations/nvim/              one Lua preview implementation for all systems
integrations/yazi/              shared Yazi configuration with OS opener rules
tests/neovim/                   shared editor regression fixtures
platforms/{windows,linux,macos}/ platform build/package/test instructions
tools/                         shared architecture/integrity/backup tools
assets/                        shared first-party application assets
legacy/tauri/                   historical Tauri source, excluded from workspace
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
| `src/`, `src-tauri/`, Tauri frontend/tooling | `legacy/tauri/`; the active ConPTY adapter lives in `crates/lumen-platform/src/windows/` |

## Dependency direction

```mermaid
flowchart TD
  Desktop[apps/lumen-desktop: Iced] --> Core[lumen-core]
  Desktop --> Media[lumen-media]
  Desktop --> Platform[lumen-platform]
  Core --> Media
  Media --> Platform
  Platform --> Windows[windows]
  Platform --> Linux[linux]
  Platform --> Mac[macos]
```

`lumen-platform` never imports core/media/application code. It returns ordinary
bytes, image buffers, PTY events and errors. `lumen-media` converts OS PDF pages
to the bounded cache format; it owns Typst/MiTeX and the disposable decoder.
`lumen-core` implements protocol/model logic once and can be tested without
Iced, wgpu, a window, Neovim or a live PTY. It may call the shared media service;
its normal dependency graph has no GUI or GPU crates.

Shared images contain immutable RGBA bytes and a stable identity, not an Iced
texture handle. Each desktop terminal view creates/reuses its own handles and
prunes them when the model releases the source. Animation frames keep identity
between positions; changing pixels creates a new identity. This preserves the
image-cache lifecycle while allowing another frontend later.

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
| Iced input, pane/tab interaction and drawing | `apps/lumen-desktop` |
| Runtime downloads, bundle layout, installer/signing | `platforms/<os>` |

Use Cargo `target.'cfg(...)'.dependencies` for OS libraries, not platform-wide
copies of the application or core. Linux enables Iced X11/Wayland only on Linux;
Windows APIs and libc are conditional dependencies. There is no runtime GUI
framework switch and no Tauri dependency in the active workspace.

## Branch and verification policy

Start new platform features on short-lived branches from `origin/main`.
The Windows release tags and historical Linux branch provide recovery points
and document the origins of the platform adapters.

`.github/workflows/ci.yml` defines build/unit/Clippy jobs on Windows, Linux and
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
