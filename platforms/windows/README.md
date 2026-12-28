# Windows development and acceptance

The only maintained Windows frontend is [Rune](../../apps/lumen-rune/README.md#源码复现).
Use `apps/lumen-rune/build.ps1` and a fresh destination. The Windows entry point
`node platforms/windows/package.mjs RUNE_ALPHA12_DIR BUILT_RUNE_EXE NEW_RUNTIME [REBUILT_LCODE]`
uses the same staging code as `apps/lumen-rune/stage.mjs`.

## Deprecated Iced · optional historical comparisons

Use `npm run test:iced` for manual regression. The historical Windows GUI
procedure below is outside the Rune build and has not been revalidated end to end.

Shared code builds from the root workspace. Platform code is under
`crates/lumen-platform/src/windows`; this directory holds Windows tooling.
The tested 0.8.1 distribution and tags remain unchanged.

For manual comparison, `cargo run --manifest-path apps/lumen-desktop/Cargo.toml -- --runtime-dir FULL_RUNTIME`
loads both ConPTY and the tool launchers from that explicit runtime. A clean
`target/` does not need DLLs staged beside the debug executable or tests.

```powershell
cargo build --workspace --release --locked --target-dir target
cargo build --manifest-path apps/lumen-desktop/Cargo.toml --release --locked --target-dir target
node platforms/windows/prepare-portable-runtime.mjs NEW_RUNTIME DOWNLOAD_CACHE
node platforms/windows/prepare-lazy.mjs PLUGIN_CACHE
node platforms/windows/iced-package.mjs NEW_RUNTIME NEW_PACKAGE target/release/lumen-iced.exe PLUGIN_CACHE PINNED_OPENCODE_EXE NOTICES
node platforms/windows/smoke.mjs NEW_PACKAGE/Lumen-Iced.exe NEW_PACKAGE NEW_EVIDENCE
# Optional SDK coverage for the object test, using Python 3.10+ and C++17
clang++ -std=c++17 -INEW_PACKAGE/sdk NEW_PACKAGE/examples/render.cpp -o sdk-example.exe
$env:LUMEN_SDK_CPP=(Resolve-Path ./sdk-example.exe).Path
$env:LUMEN_SDK_PYTHON=(Get-Command python).Source
$env:LUMEN_OBJECT_CHECK='1'
node platforms/windows/smoke.mjs NEW_PACKAGE/Lumen-Iced.exe NEW_PACKAGE OBJECT_EVIDENCE
Remove-Item Env:LUMEN_OBJECT_CHECK
$env:LUMEN_OBJECT_EVIDENCE='OBJECT_EVIDENCE'
node platforms/windows/lcode-smoke.mjs NEW_PACKAGE/Lumen-Iced.exe NEW_PACKAGE LCODE_EVIDENCE
$env:LUMEN_LCODE_EVIDENCE='LCODE_EVIDENCE'
$env:LUMEN_LCODE_ADAPTER_EVIDENCE='ADAPTER_EVIDENCE'
node platforms/windows/verify.mjs NEW_PACKAGE/Lumen-Iced.exe NEW_PACKAGE NEW_EVIDENCE
node platforms/windows/seal.mjs NEW_PACKAGE NEW_EVIDENCE
```

`prepare-portable-runtime.mjs` verifies the pinned Neovim, ConPTY, Yazi, and
MIME archives/files before assembling a fresh directory. `DOWNLOAD_CACHE` can
be empty or contain the matching inputs under the names in `runtime-inputs.mjs`.
The app and helpers build from the same checkout. `prepare-lazy.mjs` prepares the
pinned plugins in `PLUGIN_CACHE`.

The portable manifest records the source commit, source tree, source
fingerprint and runtime versions. Sealing requires the same committed source
used for assembly. Rebuilding from these inputs does not promise identical
binary or ZIP bytes across toolchains and build locations.

Prepare the pinned OpenCode build and notices as described in
`integrations/opencode/BUILD.md`. Produce ADAPTER_EVIDENCE with
`node tools/test-opencode.mjs UPSTREAM BUN RENDERER MEDIA NEW_EVIDENCE`.
The lcode acceptance uses an isolated local deterministic model, XDG directories,
real upstream TUI, ConPTY and wgpu. It does not access the user's model credentials.

Set `LUMEN_LCODE_NAVIGATION_CHECK=1` for a separate run of `lcode-smoke.mjs` to
exercise sibling project directories, jumping from a reply into an unsaved
Neovim buffer, and returning to the original reply viewport. This run also
checks a TikZ diagram and a sibling PNG in the Neovim pane. Put `pdflatex`
with the TikZ and `standalone` packages on PATH for this fixture.

The GUI runner uses actual ConPTY/Neovim/Iced/wgpu, internal input events and
screenshots. It does not replace OS keyboard/IME or multi-machine tests. When
running inside a restricted test environment, place TEMP/TMP in a writable
disposable directory to allow atomic configuration-file publication.
