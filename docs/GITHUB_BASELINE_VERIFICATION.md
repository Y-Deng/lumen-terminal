# GitHub baseline verification — 2026-10-18

Verified through the authenticated GitHub connector, independently of the local
publishing script's SUCCESS message:

- Repository: https://github.com/Y-Deng/lumen-terminal — private, owned by Y-Deng.
- `main`: `92188fb7cfb1375719366f198404fbf2f6e0dfdf`.
- Annotated `v0.10.0`: tag object `6e1c6d997beafb6bd5dc3ee53542addc382d207c`,
  pointing to the same commit. This tag is unsigned, not a cryptographic signature.
- Release: https://github.com/Y-Deng/lumen-terminal/releases/tag/v0.10.0
- All five uploaded assets' GitHub SHA-256 digests match the local backup files.
- Downloaded backup files were rehashed locally and match the original manifest.
- Bundle restoration to a new directory passed `git fsck --full`; restored tag
  commit and working tree match the baseline.

| Asset | SHA-256 |
| --- | --- |
| lumen-terminal.bundle | 0763d90c7a0557d9d1610415cdbef4eb5bea3cb2733b1177c0de67a572d7081e |
| lumen-terminal-v0.10.0-source.zip | bf898f0de1dc9c82b207b506860f09c250d79c4ebf72d667283eab08750e93fb |
| Lumen-0.10.0-windows-x64.zip | c21aa58bded80b1dc73795349fdfcc317856cb5a3712a8015ee26301aa74a32e |
| Lumen-0.10.0-windows-x64.zip.sha256 | 19a53a875d12c1b30f3a61946fe75a53acf3f9817f62a5f060381747d48e34af |
| backup.json | af4b67d45943bbd509d5cb71502bb150c35361f2270ebc122c6b546421640d51 |

The original release and `main` are left intact. Native development happens on
`iced-native`; its results must not be confused with the stable release's 97
native checks. Backup verification does not establish native feature parity.
