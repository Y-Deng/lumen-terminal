# Rune mainline

Start new branches from `origin/main`. [Rune](../apps/lumen-rune/) is the primary desktop frontend. The following records describe earlier checkpoints and their upload status at the time.

# Neovim / Lcode context checkpoint — 2026-12-01 (local only)

Branch `feature/nvim-lcode-context`, source commit `65c634d92028699a06ce07e167e7bbcadcfa7b38`, annotated tag `iced-v0.9.0-dev.12`. This feature has **not been pushed**. The source/history backup has been restored independently and checked with `git fsck`; see [EVIDENCE N6](../EVIDENCE.md). The Windows ZIP is separately hash-verified; old 0.8.1/dev.11 packages remain unchanged. Final documentation commit, backup and clean-state identity: `../../work/context-final-identity.json` relative to the repository root.

The records below describe earlier tasks, not this feature's upload status.
# Version control and recovery

## 2026-12-01 source backup

`fix/display-clarity` and the reachable annotated `iced-v0.9.0-dev.4` through `iced-v0.9.0-dev.11` tags have been pushed and read back from the private repository. Existing remote refs, including Windows 0.8.1 and main, remain unchanged. Per the user, the runtime archive stays local. See [verification and recovery](ICED_0.9.0_DEV11_GITHUB_BACKUP.md). Older no-push notes below describe their original tasks.

## Shared-workspace refactor

`main` is the shared development base for the root Cargo workspace (`0.9.0-dev.1`).
The Windows 0.8.1 release is tagged `iced-v0.8.1` and its maintenance branch is
`windows-0.8.1`. Read root STATUS and EVIDENCE for platform verification and
[architecture](ARCHITECTURE.md) for new paths. `native/` references below are historical. New source-only checkpoints
use `node tools/backup-source.mjs HEAD`; runtime release backups remain separate.

## Historical Iced mainline

2026-11-02 GitHub backup follow-up: Windows 0.7.9, 0.8.0 and 0.8.1 branches
and immutable annotated tags have now been pushed and read back from the private
repository. `main`, `iced-linux` and `deprecated-tauri` remain unchanged.
The full portable ZIP and recovery bundle are verified locally; uploading them as
Release assets is still blocked by CLI authentication. Source push is complete,
asset upload is not. See [backup verification](ICED_0.8.1_GITHUB_BACKUP.md).
The no-push statements below describe the earlier implementation tasks.

`windows-0.8.1` fixes the 0.8.0 sparse-array cache failure and repeated layout
notifications. It passed 129 GUI checks, 93 Rust tests, Clippy and Lua/LazyVim,
including high source row offsets in normal/Zen/split views with zero warnings.
See [0.8.1 evidence](ICED_0.8.1_RELEASE.md). Old refs/packages remain unchanged;
this task does not push GitHub or promote the unfinished Linux port.

Windows branch `windows-inline-lineheight` adds actual window-local inline row
reservations in Iced 0.8.0. It passed 129 GUI checks, 93 Rust tests, Clippy and
the Lua/LazyVim regressions; see [0.8.0 evidence](ICED_0.8.0_RELEASE.md).
The 0.7.9 sources/packages and mainline stay unchanged; no remote push in this task.

Local Windows maintenance branch `windows-0.7.9` fixes compact subscript placement
and separates repeated-formula layout identities. It passed 126 native GUI checks
and 93 Rust tests; see [0.7.9 evidence](ICED_0.7.9_RELEASE.md). This task did not
advance `main` or push remote refs. Prior packages and tags remain unchanged.

As of 2026-11-01, the verified Windows release is Iced 0.7.8. `main` remains
the native Iced mainline. Prior 0.7.7 and 0.7.6 sources remain immutable at
`iced-v0.7.7` and `iced-v0.7.6`; the unfinished Linux port is NOT promoted. See
[branch migration](ICED_MAIN_PROMOTION.md) and the [0.7.8 evidence](ICED_0.7.8_RELEASE.md).

- Windows runtime: `Lumen-Iced-0.7.8-windows-x64.zip`; see its checksum and release record.
- Preserved 0.7.7 ZIP SHA-256: `2fb2746e5f94bb763f20d86a4ca1aaae859432d3f68727d2c0711a45dca08c4b`
- Evidence: 123 native acceptance checks and 92 Rust tests; see the release record
  for the exact scope, failed candidate runs, and unverified OS/manual boundaries.
- Current build/run entry point: [native/README.md](../native/README.md).

## Deprecated Tauri baseline

`v0.10.0` records the Windows Tauri/React/xterm.js implementation before the
Iced migration. The existing portable release is preserved byte-for-byte.

- Portable: `Lumen-0.10.0-windows-x64.zip`
- SHA-256: `C21AA58BDED80B1DC73795349FDFCC317856CB5A3712A8015EE26301AA74A32E`
- Release evidence: 97 checks across 10 native suites; 19 manifest hashes.
- Earlier checks: 68 frontend unit, 63 browser, 28 Rust and 11 Lua tests.
- These are recorded baseline results, not a claim that a new frontend passes them.

## Branch policy

- `main`: default Iced development and maintenance. Do not merge unvalidated
  Linux work or replace existing release assets merely to update branch names.
- `iced-native`: retained Windows Iced 0.7.6 baseline; new work targets `main`.
- `windows-0.7.8` / `iced-v0.7.8`: source checkpoint and annotated tag for Windows 0.7.8.
- `windows-0.7.7` / `iced-v0.7.7`: preserved source checkpoint and tag for Windows 0.7.7.
- `deprecated-tauri`: deprecated Tauri 0.10.0 source plus archival notices.
  The original commit remains exactly recoverable at `v0.10.0`; do not delete it.
- `iced-linux`: unfinished Linux port, based on Windows `iced-v0.7.6`.
  Its draft PR targets `main`; root TASK/STATUS/EVIDENCE/HANDOFF on that branch
  record incomplete validation and handoff. `iced-linux-wip-*` tags are
  source checkpoints, not executable releases. The inherited Cargo version
  is not evidence of a validated Linux release.
- Annotated release tags are immutable. Never force-push or silently move them.
- Commit source, lockfiles, tests and documentation. Keep downloaded binaries,
  build output, WebView profiles, credentials and test scratch directories out of Git.
- Keep releases and their checksums as private GitHub Release assets, not Git blobs.
- This private project has not assigned a new license to its own code. Upstream
  dependencies and runtime distributions retain their existing licenses.

## Local backups

For a verified native release, run `node scripts/backup-native.mjs iced-v0.7.8`
from a clean project root after creating the annotated tag. The script refuses a
dirty tree and creates a new timestamped sibling backup with a verified all-refs
Git bundle, tagged source ZIP, tested portable ZIP/checksum and `backup.json`.
It never overwrites an earlier backup. Restore history into a NEW directory with:

```powershell
git clone <backup-directory>/lumen-terminal.bundle <new-directory>
git -C <new-directory> switch --detach iced-v0.7.8
git -C <new-directory> fsck --full
```

The following `backup-project.mjs` command remains specifically for the Tauri
tag. It is not the default Iced build or a Linux validation command.
The Linux checkpoint helper must protect immutable release tags and the
deprecated Tauri branch, not require `main` to keep pointing to old Tauri code.
Historical verification files describe the branch mapping at their recording
time; this policy supersedes that mapping without rewriting old evidence.

Run `node scripts/backup-project.mjs v0.10.0` from the project root. It refuses a
dirty tree and creates a new timestamped sibling backup directory. It records:

1. All local Git refs/history in a verified bundle.
2. Tagged source as a ZIP.
3. The unchanged portable ZIP and its checksum.
4. SHA-256 values and the exact tagged commit in `backup.json`.

Restore history into a NEW directory:

```powershell
git clone <backup-directory>/lumen-terminal.bundle <new-directory>
git -C <new-directory> switch --detach v0.10.0
git -C <new-directory> fsck --full
```

For immediate use, extract the portable ZIP into a NEW directory and launch
`Lumen.exe`, keeping all its sibling directories. No Node/Rust installation is
needed to run it. Windows requires WebView2. Existing user shell/editor files are
not part of this project backup; save those separately.

For rebuilding source, install the toolchains described in README, run `npm ci`,
then prepare the pinned ConPTY and Yazi runtimes. Neovim v0.12.6 is also needed:
use the preserved portable `nvim/` runtime, and copy its bundled Neovim license
to the parent `LICENSE.txt` expected by `package-portable.mjs`.
Set `LUMEN_NVIM_RUNTIME` to that runtime directory when packaging.
Some historical native test scripts use the original `../../work/` fixture
layout; a fresh clone must recreate those fixtures or use the portable acceptance
entry point with its documented prerequisites. Source ZIP/bundle alone does not
contain dependencies, toolchains, download caches or the built portable runtime.

A local backup on the same disk is not disaster recovery. GitHub backup is only
confirmed after comparing remote branch/tag commits and downloading/verifying
the uploaded assets. GitHub authentication credentials are never included.
