# Development workflow

Read [architecture](docs/ARCHITECTURE.md) and [STATUS](STATUS.md) first.
Work in the root Cargo workspace. `legacy/tauri` is an archive, not a dependency.
Keep user configurations, generated runtime files and old releases unchanged.

For the 2026-12-01 Mac handoff, start from `origin/feature/macos-dev` (fixed
checkpoint `macos-dev-base-2026-12-01`). It includes Windows dev.15 fixes not yet
merged into `main`. Keep using the shared core: this is a source checkpoint, not
a permanent platform fork. Once integrated, start from the updated `origin/main`.

```sh
git fetch origin
git switch -c feature/macos-pdf origin/feature/macos-dev
# For a Linux task use a different short-lived branch, e.g. feature/linux-runtime.
```

```sh
cargo build --workspace --locked
cargo test --workspace --locked
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
node tools/check-architecture.mjs
```

Rust is pinned by `rust-toolchain.toml`. Node 22+ runs repository tooling only;
there is no Node/WebView requirement in the application. Avoid updating unrelated
locked dependency versions while changing a single platform.

For model-only work use `cargo test -p lumen-core --locked`. For platform changes
run that platform's real PTY/decoder tests as well as the shared suite. Windows
package/GUI evidence commands are in `platforms/windows/README.md`; Linux and
macOS instructions explicitly list what remains unverified.

Use one commit series for a shared change, not copied fixes on each OS branch.
Record a failing reproduction before claiming a regression is fixed. Formula
changes require expand/collapse, ordinary/Zen/split, repeated formulas and scroll
tests; image identity/cache changes also require animation and cleanup coverage.

Keep immutable release tags, archive manifests and prior evidence. A new test
run must use fresh runtime/evidence directories. A source push does not imply
that binaries were uploaded or that another operating system was validated.

Before handoff update TASK.md, STATUS.md, EVIDENCE.md and HANDOFF.md from actual
files and logs. Mark historical results as historical. Include failures,
uncommitted changes and remaining environment requirements; exclude secrets.
