# Iced 0.8.1 GitHub code backup — 2026-11-02

This follow-up performs version control and backup only. No runtime source or
portable files were modified; the 129 GUI checks, 93 Rust tests and Lua/Clippy
results in [the release report](ICED_0.8.1_RELEASE.md) are prior verified results,
not tests rerun during this backup operation.

## Remote source verification

Repository: https://github.com/Y-Deng/lumen-terminal (private, independently
confirmed through the GitHub connector).

An atomic SSH push created these previously absent branches and tags. No force
push, existing tag movement or mainline merge was used. `git ls-remote` then
returned the exact commits/tag objects below:

| Ref | Commit |
| --- | --- |
| `windows-0.8.1`, `iced-v0.8.1^{}` | `a0b15efe5b1ae86e584fa762beb252d87bb86067` |
| `windows-inline-lineheight`, `iced-v0.8.0^{}` | `e7a130490a4abf1577d64b1a3a430605f98876bc` |
| `windows-0.7.9`, `iced-v0.7.9^{}` | `59b5e4c51b844df959a3d432adc2fba425a4f6cc` |

The annotated `iced-v0.8.1` tag object is
`ea031c7ff81cb672a60e539392d7725a74359077`. The version branch may receive this
documentation follow-up; the tag continues to identify the exact tested source.

Preserved remote refs were also checked:

- `main`: `b2717312a0a0694cf48ed3e21f3dec5c8ea2464b`.
- `deprecated-tauri`: `9a3a172cc64a9f8c9887d676355b9e6095139f1a`.
- `iced-linux`: `94e28369c5f63d67c2d2d75aa54665433ac21538`.

Linux remains unfinished/unvalidated. This backup does not promote it.

Machine-readable evidence (relative to this repository):
`../../work/iced081-github-backup/remote-verification.json`.

## Local recovery backup

The existing non-overwritten backup is
`../backups/Lumen-Iced-0.8.1-2026-11-02T04-32-50-307Z/`.
Its four data-file SHA-256 hashes were rechecked during this task, and
`git bundle verify` succeeded (exit 0, complete history). The earlier
`restore-verification.json` records a fresh clone/checkout, clean restored tree,
`git fsck --full`, matching commit/tree and all backup file hashes. Its
`remotePushed=false` field is a historical record from before today's upload.

| File | SHA-256 |
| --- | --- |
| `lumen-terminal.bundle` | `0efe534d8b1243f65066c5afd36c32324b1688631669681335b5dbaee646bf0e` |
| `lumen-terminal-iced-v0.8.1-source.zip` | `1d0fc1505256bf02b26b1b7d0a96fdf7776f13b4bc5dfa3e8fffc4817ce3d33a` |
| `Lumen-Iced-0.8.1-windows-x64.zip` | `8e19d40f89d1da9d1bb07e4a8b8ca7f9ed9d8e69128536fd5238414e13c4a8ca` |

The bundle includes previous Windows, Tauri and unfinished Linux history. It is
not a claim that every contained branch has passed runtime verification.

## Limitations and recovery commands

Source commits and version refs are backed up remotely. **The portable ZIP,
bundle and source ZIP have not been uploaded as GitHub Release assets in this
task.** The CLI API returned HTTP 403 and `gh auth status` reported an invalid
credential; the existing noninteractive credential helper was unavailable. The
browser fallback timed out. No credentials were printed or saved in evidence.

Git for Windows' bundled SSH/sh failed with `NtCreateDirectoryObject` access
denied. Using the installed Windows OpenSSH executable via `GIT_SSH` succeeded:

```powershell
$env:GIT_SSH='C:\Windows\System32\OpenSSH\ssh.exe'
$env:GIT_SSH_VARIANT='ssh'
git ls-remote --heads --tags origin
git bundle verify <backup-directory>/lumen-terminal.bundle
git clone --no-checkout <backup-directory>/lumen-terminal.bundle <new-directory>
git -C <new-directory> checkout --detach iced-v0.8.1
git -C <new-directory> fsck --full
```

To finish off-disk binary backup later, restore normal GitHub CLI authentication,
create a release for the existing immutable tag, upload the preserved assets
without replacement, then download and hash each file. Do not mark that step
complete merely because source refs are present on GitHub.
