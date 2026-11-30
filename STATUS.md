# STATUS — Yazi 预览残留修复

2026-11-30，Windows 0.9.0-dev.9；本轮 Y 系列，S/A/Q 系列为历史记录。

## 已完成和已验证

- 真实复现 PNG→文本图片残留；修复空格覆盖 SIXEL 的清理，保留未覆盖区域和 Kitty 图层（Y1）。
- 浮窗缩小时裁剪屏幕外 SIXEL；真实 Yazi 探针在切换、缩小、再放大后均无残留（Y1）。
- 最终 release、124 项 Rust、Clippy、60 次启动压力、Lua/LazyVim 和退出延迟通过（Y2）。
- 最终 138 项 GUI 检查通过，包括图片→文本/目录、浮窗/缩放快速切换、Neovim/Kitty/SIXEL/公式/PDF/退出；已查看最终清理截图（Y2）。
- Lcode 两条路径各 22 项、配置共享 6 项、OpenTUI 组件 70 次、公式 36 组通过（Y2）。
- 实现提交 b2a8f010b489abba86b6f66204578608bd1e5d9f 已做源码备份和独立恢复；旧版哈希和标签核验未变（Y3）。

## 交付与版本

程序 ../Lumen-Iced-0.9.0-dev.9-windows-x64/Lumen-Iced.exe；同名 ZIP 的 9509 个载荷哈希校验通过（Y3）。
Windows 0.8.1、dev.8 及其他旧发行物保留。本轮修复和 Windows 交付已完成，无剩余实现或封包工作。
最终文档提交、标签和完整源码备份核验索引为 ../../work/yazi-clear-final-identity.json（Y3）。

## 阻塞、未验证与已知限制

无待用户解除的阻塞。失败捕获、窗口零尺寸和首次网络限制均记录于 Y1/Y2；最终回归通过。
物理键鼠/IME、用户原始论文、任意 Yazi 自定义插件、Linux/macOS 本轮未验证。
旧 OpenCode/LaTeX 兼容限制保持；此前上游整仓类型检查失败为历史结果，本轮未重跑。
本轮未推送 GitHub；源码备份与运行 ZIP 分开核验，不代表远端资产备份。最终工作树状态见上述身份索引及实际 git status。
