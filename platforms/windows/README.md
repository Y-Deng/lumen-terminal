# Windows development and acceptance

For the primary [Rune desktop](../../README.md), see the root development commands. The Iced procedures below cover compatibility builds.

Shared code builds from the root workspace. Platform code is under
`crates/lumen-platform/src/windows`; this directory holds Windows tooling.
The tested 0.8.1 distribution and tags remain unchanged.

For development, `cargo run -p lumen-iced -- --runtime-dir FULL_RUNTIME`
loads both ConPTY and the tool launchers from that explicit runtime. A clean
`target/` does not need DLLs staged beside the debug executable or tests.

```powershell
cargo build --workspace --release --locked
node platforms/windows/prepare-portable-runtime.mjs NEW_RUNTIME DOWNLOAD_CACHE
node platforms/windows/prepare-lazy.mjs PLUGIN_CACHE
node platforms/windows/package.mjs NEW_RUNTIME NEW_PACKAGE target/release/lumen-iced.exe PLUGIN_CACHE PINNED_OPENCODE_EXE NOTICES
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
