# Version control and recovery

## Current mainline: Iced

As of 2026-10-20, `main` is the native Iced mainline. It was fast-forwarded
from the Tauri ancestor to the verified Windows Iced 0.7.6 code
(`c184f22461a493236f8b27b1042d9df60e5bf192`), with documentation-only changes.
The unfinished Linux port was NOT promoted. See [branch migration](ICED_MAIN_PROMOTION.md).

- Windows runtime: `Lumen-Iced-0.7.6-windows-x64.zip`
- SHA-256: `94d6c099c69da8a94ccf12dac057c0ced884f0562dc73aa4c7b07903857dc4d8`
- Historical evidence: 114 native acceptance checks and 87 Rust tests.
  A branch change does not rerun those tests or establish new platform support.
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
- `deprecated-tauri`: deprecated Tauri 0.10.0 source plus archival notices.
  The original commit remains exactly recoverable at `v0.10.0`; do not delete it.
- `iced-linux`: Linux Iced 0.7.7 preview, based on `iced-native` / `iced-v0.7.6`.
  Ubuntu 24.04 / WSLg X11 build, 91 Rust tests, 114 GUI checks and portable
  packaging are verified in EVIDENCE E13. Its PR remains draft pending Windows
  regression and manual input checks. `iced-linux-wip-*` tags still describe
  older unvalidated source checkpoints, not the new preview package.
- Annotated release tags are immutable. Never force-push or silently move them.
- Commit source, lockfiles, tests and documentation. Keep downloaded binaries,
  build output, WebView profiles, credentials and test scratch directories out of Git.
- Keep releases and their checksums as private GitHub Release assets, not Git blobs.
- This private project has not assigned a new license to its own code. Upstream
  dependencies and runtime distributions retain their existing licenses.

## Local backups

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
