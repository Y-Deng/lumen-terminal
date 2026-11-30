# Windows development and acceptance

Shared code builds from the root workspace. Platform code is under
`crates/lumen-platform/src/windows`; this directory holds Windows tooling.
The tested 0.8.1 distribution and tags remain unchanged.

For development, `cargo run -p lumen-iced -- --runtime-dir FULL_RUNTIME`
loads both ConPTY and the tool launchers from that explicit runtime. A clean
`target/` does not need DLLs staged beside the debug executable or tests.

```powershell
cargo build --workspace --release --locked
node platforms/windows/package.mjs RUNTIME_SEED NEW_PACKAGE target/release/lumen-iced.exe PLUGIN_CACHE PINNED_OPENCODE_EXE NOTICES
node platforms/windows/smoke.mjs NEW_PACKAGE/Lumen-Iced.exe NEW_PACKAGE NEW_EVIDENCE
node platforms/windows/lcode-smoke.mjs NEW_PACKAGE/Lumen-Iced.exe NEW_PACKAGE LCODE_EVIDENCE
$env:LUMEN_LCODE_EVIDENCE='LCODE_EVIDENCE'
$env:LUMEN_LCODE_ADAPTER_EVIDENCE='ADAPTER_EVIDENCE'
node platforms/windows/verify.mjs NEW_PACKAGE/Lumen-Iced.exe NEW_PACKAGE NEW_EVIDENCE
node platforms/windows/seal.mjs NEW_PACKAGE NEW_EVIDENCE
```

`RUNTIME_SEED` can be an existing complete Iced portable runtime: it supplies
third-party Neovim, Yazi, ConPTY, MIME plugin files and licenses. All application
and helper executables are rebuilt from this workspace; no Tauri executable is
required. Use a fresh destination. `PLUGIN_CACHE` has `inventory.json` and a
`plugins/` directory; `prepare-lazy.mjs` downloads the pinned revisions when needed.

`prepare-windows-runtime.mjs` prepares pinned ConPTY; `prepare-yazi.mjs` prepares
pinned Yazi/MIME assets under ignored `runtime/windows`. These helpers are not
yet a complete fresh Neovim/portable bootstrap. Keep the verified runtime seed
or implement and verify a complete pinned Windows runtime preparer before
claiming packaging works from only a fresh source clone.

For dev.5, prepare the pinned OpenCode build and notices as described in
`integrations/opencode/BUILD.md`. Produce ADAPTER_EVIDENCE with
`node tools/test-opencode.mjs UPSTREAM BUN RENDERER MEDIA NEW_EVIDENCE`.
The lcode acceptance uses an isolated local deterministic model, XDG directories,
real upstream TUI, ConPTY and wgpu. It does not access the user's model credentials.

The GUI runner uses actual ConPTY/Neovim/Iced/wgpu, internal input events and
screenshots. It does not replace OS keyboard/IME or multi-machine tests. When
running inside a restricted test environment, place TEMP/TMP in a writable
disposable directory to allow atomic configuration-file publication.
