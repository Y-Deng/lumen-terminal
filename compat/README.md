# Windows Zellij graphics byte path

## Root cause (2026-10-17, this Windows machine)

Image producer → inner ConPTY → Zellij → outer ConPTY → Lumen parser → canvas.

The official Windows Zellij 0.45.1 calls kernel32 CreatePseudoConsole directly.
On Windows build 26100.8875 the resulting system conhost discards both Kitty APC
and SIXEL DCS. The producer emits them, but Zellij's inner-PTY debug capture does
not receive them. A Kitty capability probe on the outer terminal succeeding does
not establish that the inner PTY can transmit image data.

The standalone `conpty_probe` bypasses Zellij and the renderer. Flags 0, 1, 2, 4,
7 and 8 all lose both protocols with system ConPTY, while the same bytes survive
all six cases with Microsoft ConPTY 1.25.260930003. Exact captured bytes and
hashes are in `native-test-results/conpty/result.json`.

Lumen previously depended on portable-pty's bare `LoadLibrary("conpty.dll")`:
this machine happened to find WezTerm's 1.22 runtime on PATH. That explained why
direct Lumen/Yazi previews worked while Zellij panes did not.

## Fix and scope

- Pin Microsoft's signed x64 ConPTY 1.25.260930003 DLL **and** its matching
  OpenConsole.exe. Never replace a Windows system file.
- Load by absolute executable-relative path with restricted dependency search.
  Missing files, missing exports or an already-loaded conflicting DLL are errors,
  not silent fallback to system ConPTY.
- Lumen pins the module before portable-pty first resolves its API table.
- The ConPTY patch routes create, resize and close through the **same**
  runtime table, without modifying the protocol bytes.
- A separate SIXEL patch corrects a relative/absolute coordinate mix-up when
  replacing a fully covered old image away from the pane origin. The regression
  harness includes the real upstream SIXEL module and decoder. The 0.6 patch
  also allocates monotonic IDs in the shared store instead of using its length:
  deleting an old entry must not alias another pane's live image. All five cases
  pass; pristine 0.45.1 fails non-origin replacement, repeated replacement and
  cross-pane allocation after reaping.
- Backport the source-crop cache key from upstream PR #5623, commit
  `03a8570c237b7f4e56fd4c213e9fd68ca42bdd3b`, then also include actual scaled
  pixel size (font/DPI changes) and delete old image-scoped placements when their
  host image ID changes. See https://github.com/zellij-org/zellij/pull/5623.
  The patch includes its upstream output/grid/store regressions. The focused
  store harness runs 12 tests against the real store; it is not a claim that the
  complete upstream test suite was run.
- This is a locally built Zellij 0.45.1 compatibility variant, not an official
  Zellij release binary. The original installed Zellij/configuration is retained.
- Only Lumen child shells get the bundled Zellij directory prepended to PATH;
  system PATH and other terminals are unchanged.
- Serialize Windows size queries and complete flushed stdout frames using the
  stdout lock. Without it, the 50ms resize poll can trigger ConPTY's CPR request
  and cursor restore halfway through an APC packet. This was captured in a real
  failing run, with CSI 6n and CUP embedded in base64. The dedicated baseline
  is `zellij-before-output-lock`; ordered-byte validation rejects that trace.
  This is a local Zellij workaround, not a global fix for unrelated clients.

## Reproduce

Requires Windows x64, Node, Git, Visual Studio C++/SDK, Rust 1.91+ for Lumen,
and Rust 1.95 with llvm-tools for Zellij. Network is used only for explicit
dependency/runtime preparation, not by the terminal renderer.

```powershell
node scripts/prepare-windows-runtime.mjs
rustup toolchain install 1.95.0 --profile minimal --no-self-update
rustup component add llvm-tools --toolchain 1.95.0
node scripts/build-zellij-windows.mjs
node scripts/conpty-diagnostic.mjs
npm run desktop:build
npm run test:zellij
$env:LUMEN_DISABLE_SIXEL = '1'
npm run test:zellij
Remove-Item Env:LUMEN_DISABLE_SIXEL
node scripts/test-zellij-sixel.mjs
node scripts/test-zellij-kitty.mjs
```

The source archive, NuGet package and their SHA-256 values are pinned in the
scripts. `zellij-windows-conpty.patch`, `zellij-sixel-replacement.patch` and
`zellij-kitty-crop.patch`, and `zellij-windows-output-lock.patch` apply to
pristine v0.45.1; copy
`src-tauri/src/conpty_runtime.rs` into `zellij-server/src/conpty_runtime.rs`.
The Windows no-web build uses `--locked --release --no-default-features` and
LLVM's archiver (MSVC's in-place archive replacement failed in this environment).
Web-server support is not included; bundled standard WASM plugins are included.

The native test starts unique disposable Zellij sessions, uses isolated config,
data and temp directories, renders actual CLI-generated images, and checks pixels
and geometry. It never kills an unrelated session or changes user keybindings.
Official baseline failures are retained separately from patched acceptance.

`node scripts/test-zellij-sixel.mjs` runs the five SIXEL lifetime/replacement tests
against the built source and a pristine source tree. By default those live at
`../../work/zellij-0.45.1/source/zellij-0.45.1` and
`../../work/zellij-patch-check/zellij-0.45.1`. This deliberately checks that the
unpatched cases fail; it is an A/B regression, not a test to ignore.
`node scripts/test-zellij-kitty.mjs` uses the same trees and their compiled
base64 dependency to test the actual store and upstream store tests. Its local
DTO definitions contain no cache logic. The two added crop/zoom isolation cases
fail on pristine 0.45.1 and pass on the patched implementation.
Yazi 26.9.1 prefers SIXEL when Zellij advertises both protocols. Its preview
must not be labeled as Kitty merely because TERM was set to xterm-kitty.
`LUMEN_DISABLE_SIXEL=1` disables both SIXEL decoding and its capability report
at app launch. The Kitty-only native suite verifies Yazi's report says KgpOld;
the default suite verifies Sixel. Both test preview pixels, split boundaries,
resize/fullscreen/font zoom, a 45-file scroll round trip, text selection and quit.
Reports go to separate `zellij/` and `zellij-kitty-only/` evidence directories.
Both also run 12 real clear/redraw transitions while Windows size polling is
active, and reject CSI injection inside APC. `node --test
scripts/graphics-trace.test.mjs` checks the validator, including out-of-order
raw Tauri delivery (the trace must first be sorted by channel sequence index).

Lumen 0.6 also waits for the pinned ImageAddon's asynchronous SIXEL WASM decoder
before starting a PTY, and clears all graphics after queued output on shell EOF.
Linux/WSL/macOS work is deferred; this release's acceptance is Windows only.

Passing this suite is not full Kitty/SIXEL/Zellij certification. See the main
README for renderer limits and untested platforms.
