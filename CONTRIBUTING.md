# Development workflow

Read [architecture](docs/ARCHITECTURE.md) and [STATUS](STATUS.md) first.
Rune is the only maintained frontend. Put desktop work in `apps/lumen-rune`
and shared changes in `crates/` and `integrations/`. Until this local candidate
lands, base dependent work on `refactor/rune-only-20261228`.
[Iced](apps/lumen-desktop/README.md) is deprecated. Preserve user configurations, generated
runtimes and older releases. The Tauri code under `legacy/` is historical.

```sh
git switch -c feature/rune-preview refactor/rune-only-20261228
rustup toolchain install 1.99.1 1.91.1 --component rustfmt --component clippy
npm run build
npm run check
npm test
npm run lint
cargo +1.99.1 fmt --manifest-path apps/lumen-rune/Cargo.toml --check
cargo fmt --all --check
cargo test --workspace --locked
node --test tools/opencode/patches.test.mjs
```

Node 22+ and Git prepare the pinned Rune checkout and patched export under
`runtime/`. These are disposable build inputs. Edit the tracked patches and
sources under `apps/lumen-rune` and regenerate the export in a fresh directory.
Rune has its own Cargo.lock and Rust 1.99.1 toolchain. The root workspace uses
Rust 1.91.1 and contains only the four shared crates, including with `--workspace`.
Keep the root and Rune lockfiles consistent with shared changes. The archived
Iced workspace has its own lockfile. Only `npm run test:iced` and the manual
`iced-manual.yml` workflow run those tests. They are outside the Rune merge checks.
For packaging see [macOS](platforms/macos/README.md),
[Linux](platforms/linux/README.md) and [Windows](apps/lumen-rune/README.md).

After the integration lands, start short-lived `feature/*` or `fix/*` branches
from freshly fetched `origin/main` on both platforms. Keep `experimental/rune`
as a historical reference. Do not maintain a parallel feature queue there.
CI runs on pull requests and manual dispatch. Push runs cover `main`,
`feature/**`, `fix/**` and `refactor/**`, except changes confined to Markdown
or the archived `legacy/**` and `apps/lumen-desktop/**` directories.
Keep `package.json` and the nested Rune manifest/lock version in sync.
Root crates have their own version. Confirm with
`node tools/check-architecture.mjs --rune` after `npm run rune:prepare`.
The three OS build matrices do not run packaged GUI acceptance tests.

For model-only work use `cargo test -p lumen-core --locked`. For platform changes
run that platform's real PTY/decoder tests as well as the shared suite. Check [STATUS](STATUS.md) for platform-specific limits.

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
