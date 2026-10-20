# Iced 主分支调整 — 2026-10-20

用户授权将 Iced 作为主线、旧 Tauri 作为弃用分支。本次是版本管理调整，
不是新功能开发、重新发布程序或 Linux 验收。

## 新的分支关系

- `main`：从原 Tauri 提交快进到 Windows Iced 0.7.6，再提交主线说明。
- `deprecated-tauri`：从原 `main` 的
  `92188fb7cfb1375719366f198404fbf2f6e0dfdf` 建立，只新增弃用说明。
- `iced-native`：保留在 `c184f22461a493236f8b27b1042d9df60e5bf192`，
  作为原 Iced 0.7.6 引用；后续主线开发使用 `main`。
- `iced-linux`：保持独立的未验证开发分支，允许同步主线文档，
  不把 Linux 程序改动合入 `main`；草稿 PR #1 的目标调整为 `main`。

`v0.10.0`、`iced-v0.7.6`、既有 Linux WIP 标签全部保留且不可移动。
现有 Windows 运行目录、ZIP 和用户配置不在本次改动范围。
根目录 `src/`、`src-tauri/` 与 npm 工具暂时保留为遗留源码；
未进行删除或目录搬迁，当前 Iced 入口明确为 `native/`。

## 验证标准与记录边界

- 迁移前已实时核对远端引用；默认分支名原本就是 `main`。
- `git merge-base --is-ancestor main iced-native` 在迁移前退出 0，
  因而无需 force push、重写历史或重置分支。
- `main` 的程序源码、依赖锁文件、测试、插件和打包工具应与 `iced-v0.7.6` 相同；
  主线迁移仅增加或修改 Markdown 文档。
- `deprecated-tauri` 相对 `v0.10.0` 只允许归档说明差异。
- Linux 同步仅涉及文档和备份工具；原适配源码及未验证状态不因迁移改变。
- 发布前检查文档链接、`git diff --check`，并核对原 Windows ZIP 的 SHA-256。
- 推送后必须重新查询远端分支/标签、默认分支及 PR 的 base/head/draft 状态。

Windows 历史验收见 [0.7.6 发布记录](ICED_0.7.6_RELEASE.md)，不是本次重跑。
旧报告中“main 是 Tauri”的描述保留为历史记录；当前分支政策以
[VERSION_CONTROL.md](VERSION_CONTROL.md) 为准。Linux 的当前四份总结位于 `iced-linux`。

## 备份与恢复

迁移前的完整 Git bundle、源码与两个 Windows ZIP 已保存在
`../../backups/iced-linux-wip-20261020-r1-39ee33a`（相对仓库根目录）。
该目录的 `backup.json` 和校验日志为先前备份证据，不表示已包含本次新提交。
本次迁移后的备份另建 `../../backups/iced-main-promotion-20261020-*`，
只有其 `verification.json` 记录远端核验及恢复成功时才视为完成。
新旧备份均保留；同磁盘副本不是异地容灾，ZIP/bundle 不自动成为 GitHub Release 资产。

在新目录中恢复指定备份，不覆盖现有工作区：

```powershell
git clone "<备份目录>/lumen-terminal.bundle" "<新的恢复目录>"
git -C "<新的恢复目录>" switch main
git -C "<新的恢复目录>" fsck --full
```

原始 Tauri 源码使用 `git switch --detach v0.10.0`，
原 Iced 源码使用 `git switch --detach iced-v0.7.6`。
