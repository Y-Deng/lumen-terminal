# 开发任务

将已验证的 macOS 运行包源码保存到 GitHub，再把 Rune 整合到默认分支 `main`，作为后续桌面开发入口。保留 Iced 的构建与回归测试能力。

- macOS 工作保存在 `feature/macos-runtime` 的 `2bb54d9`。
- Rune 基于 `experimental/rune` 的 `d757bd6`，合并后从 `main` 开发。
- 验收覆盖默认构建入口、共享终端逻辑、macOS 运行包、中文显示、Neovim 的 PDF 和公式预览。见 [STATUS](STATUS.md) 和 [EVIDENCE](EVIDENCE.md)。
- 保留既有提交、标签、历史发行包和本地应用。本轮提交源码，未创建二进制发行版。
