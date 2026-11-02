# macOS port entry point

Reuse the root workspace, shared Iced application, terminal/media crates and Lua
integration. Do not copy the Windows or Linux application into another tree.
OS implementation belongs in `crates/lumen-platform/src/macos`.

```sh
cargo check --workspace --all-targets --locked
cargo test --workspace --locked
cargo build --workspace --release --locked
node tools/check-architecture.mjs
```

The macOS 26 arm64 CI runner passed the workspace compile check and Rust tests.
Release packaging and interactive desktop validation still require a Mac
desktop session. See the [PR checks](https://github.com/Y-Deng/lumen-terminal/pull/2/checks).

Implemented foundation: portable PTY shell selection, extensionless tool paths,
isolated application state under `~/Library/Application Support/LumenIced`,
shared Neovim/Yazi launchers and renderer-neutral pixels. PDF currently returns
an explicit unsupported error. Process cleanup currently uses portable-pty's
child killer; robust ownership of descendant/background jobs is still required.

Next work, in order:

1. Compile/test on actual Apple Silicon, then Intel if supported.
2. Implement macOS PDF rendering and robust process-tree lifetime handling.
3. Prepare pinned Neovim/Yazi, native Lua extensions, fonts and licenses for each
   architecture; do not reuse Windows/Linux binaries.
4. Assemble an `.app` with GUI executable in `Contents/MacOS` and the complete
   tool runtime in `Contents/Resources/lumen`; implement/sign/verify the installer.
5. Validate Metal, IME/clipboard, Retina/DPI, modifier keys, formulas, images,
   splits, scrolling and exit cleanup. Migrate the GUI acceptance fixtures.

No macOS runnable package, signing or notarization is claimed by this refactor.
