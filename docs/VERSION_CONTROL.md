# Version control and recovery

## Stable baseline

`v0.10.0` records the Windows Tauri/React/xterm.js implementation before the
Iced migration. The existing portable release is preserved byte-for-byte.

- Portable: `Lumen-0.10.0-windows-x64.zip`
- SHA-256: `C21AA58BDED80B1DC73795349FDFCC317856CB5A3712A8015EE26301AA74A32E`
- Release evidence: 97 checks across 10 native suites; 19 manifest hashes.
- Earlier checks: 68 frontend unit, 63 browser, 28 Rust and 11 Lua tests.
- These are recorded baseline results, not a claim that a new frontend passes them.

## Branch policy

- `main`: stable Tauri baseline and independently reviewed maintenance.
- `iced-native`: additive native frontend development. Do not replace the stable
  executable or claim feature parity until native acceptance passes.
- `iced-linux`: unfinished Linux port based on Windows `iced-v0.7.6`.
  Tags named `iced-linux-wip-*` are source checkpoints, not validated releases.
  The inherited Cargo version is not a Linux release announcement. See the root
  TASK.md, STATUS.md, EVIDENCE.md and HANDOFF.md before continuing work.
- Annotated release tags are immutable. Never force-push or silently move them.
- Commit source, lockfiles, tests and documentation. Keep downloaded binaries,
  build output, WebView profiles, credentials and test scratch directories out of Git.
- Keep releases and their checksums as private GitHub Release assets, not Git blobs.
- This private project has not assigned a new license to its own code. Upstream
  dependencies and runtime distributions retain their existing licenses.

## Local backups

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
