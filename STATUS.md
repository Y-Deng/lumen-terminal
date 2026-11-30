# STATUS — Alt+F 浮窗切换

2026-11-30，Windows 0.9.0-dev.7；本轮证据 A1–A4。dev.6 的 Q 系列是历史结果。

## 已完成

- Alt+F 在自动应用透传和手动透传中保留给 Lumen；退出临时窗格按键模式。
- 浮窗切换清除最大化状态；不关闭底层会话。更新状态栏及使用说明。
- 两个回归单测通过，覆盖不同快捷键状态、无平铺窗格、最大化、对话框与额外修饰键（A1）。

- Release 构建、120 项 Rust、Clippy、134 项既有 GUI、20 项 Lcode、70 次组件测试与 36 组公式语料通过（A2）。
- 源码实现已本地提交并完成 bundle 独立恢复验证（A4）。

## 交付与当前状态

- 新程序 ../Lumen-Iced-0.9.0-dev.7-windows-x64/Lumen-Iced.exe；同名目录 ZIP 的 9466 个载荷文件核验通过，无额外文件（A3）。
- 旧 dev.6 程序、ZIP、标签保留；0.8.1 标签未变。本轮范围内无剩余代码/封包任务。
- 实现提交 819dee901a0a6b48cc57afb7883dc5de7d11c9af；最终文档 checkpoint、dev.7 标签、备份与干净 Git 状态索引见 ../../work/altf-final-identity.json。
- 没有进行 GitHub 推送。

## 阻塞、未验证和已知限制

无待用户解除的阻塞。物理键盘/IME、真实模型账户、Linux/macOS 未验证。
Alt+F 是保留键，不再传给内部应用；显式退出会话仍使用 exit 或关闭窗格操作。
dev.6 的完整 LaTeX 宏包、嵌套 Markdown、部分图片/文本选择和上游退出等待限制保持不变。
