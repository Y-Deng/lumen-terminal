# Pinned OpenCode presentation fork

Source: `anomalyco/opencode`, v2.4.3, commit
`4e517ca4987fd57daffef1b47dd16c31c165b114` (MIT).
Download `https://codeload.github.com/anomalyco/opencode/zip/4e517ca4987fd57daffef1b47dd16c31c165b114`.
Archive SHA256: `61455037b4841ae09b28ffaa5d7e116d8aed9d17cd2e3cedc0013e0ef03312e5`.
Use Bun 1.4.4. Do not edit the system-wide OpenCode install.

From Lumen, `node tools/prepare-opencode.mjs ABSOLUTE_UPSTREAM_DIR` copies
the adapter, its tests, pinned pnpm lock/workspace, TS workspace source mappings,
and applies scoped upstream patches: TextPart Markdown blocks, normal TUI
completion receipt, owned-server stdin lease closure, and console-stream shutdown
(pipe output still drains before exit). The Windows launcher has a bounded
owned-job cleanup fallback; see NOTICE.md. The deeper upstream global finalizer
hang remains unresolved, so do not describe it as fixed within upstream Effect/Bun.
The skin uses channel `latest` to share OpenCode's database, service registration
and TUI preferences. It discovers an existing service without replacing it for
the `-lumen.3` version suffix; otherwise its owned backend inherits saved service
environment settings. The launcher passes user CLI arguments through unchanged.
Test both paths with `platforms/windows/lcode-smoke.mjs`: the optional fourth
argument is the official 2.4.3 executable, used with isolated fixture directories.

Install dependencies inside the extracted tree. The normal upstream command is
`bun install --frozen-lockfile`. In this restricted Windows environment that
failed with `EBADF` accessing temporary paths. The recorded fallback was
pnpm 10.23.0 with `--config.package-manager-strict=false
--config.node-linker=hoisted --config.inject-workspace-packages=true
--config.package-import-method=copy install --ignore-scripts`.
It materialized dependencies but ended with `EPERM` linking workspace packages.
The checked-in `lumen.tsconfig.json` maps workspace imports directly to their
source; the actual CLI build and adapter tests then succeeded. A fresh install
on another machine has **not** been validated. Do not describe the failed
dependency installation or the whole upstream monorepo typecheck as passed.

From the prepared upstream root, with Bun 1.4.4 first in PATH:

```powershell
$env:OPENCODE_VERSION='2.4.3-lumen.3'
$env:OPENCODE_CHANNEL='latest'
$env:OPENCODE_TARGET='windows-x64'
bun --tsconfig-override ./lumen.tsconfig.json packages/cli/script/build.ts --single --skip-install --skip-web-ui --outdir=lumen-dist
```

The build script recreates `packages/cli/lumen-dist`; use only a disposable,
verified source checkout. Result: `packages/cli/lumen-dist/cli-windows-x64/bin/opencode.exe`.
The upstream default build does not include the browser/Web UI here.

Adapter tests run from `packages/tui`, with TERM_PROGRAM=LumenIced,
LUMEN_RICH_RENDERER pointing to the tested `lumen-rich.exe`, and LUMEN_MEDIA_DIR
to the matching package. `bun --tsconfig-override ../../lumen.tsconfig.json test
./test/lumen-markdown.test.ts --rerun-each 10` runs real Markdown/ImageRenderables.
`node ../../node_modules/@typescript/native/bin/tsc -p ../../lumen-adapter.tsconfig.json`
checks the adapter scope; this is not an all-upstream typecheck.

Run `node tools/opencode-notices.mjs UPSTREAM NEW_NOTICES_DIR` from Lumen after
building. It records binary/adapter/lock hashes and copies the upstream MIT
license and installed dependency notices (a superset including build tools).
Pass this directory as the final argument of `platforms/windows/package.mjs`.
All integration scripts, locks and tests are source-controlled; large downloaded
source, dependencies, binaries and test accounts stay outside Git.
