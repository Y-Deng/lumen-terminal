# TASK — Alt+F 浮窗切换修复

2026-11-30（Asia/Shanghai），Windows 0.9.0-dev.7，分支 feature/pane-opencode-tui。
起点 iced-v0.9.0-dev.6 / f6cafd905fc779d17a8e2e169fd1220397ace71b。

## 目标与范围

修复 Alt+F 被 Lcode 应用快捷键透传吞掉，以及最大化窗格绕过浮窗可见性层的问题。
Alt+F 为 Lumen 保留的显示/隐藏浮窗组快捷键，包括 TUI 与透传模式；再次按下恢复原会话。
切换清除窗格最大化和暂存的窗格按键模式，不终止进程、不删除回复或图片。

## 非目标与约束

- 不改变 Ctrl+P 等 OpenCode 原生快捷键及 Ctrl+G 的其他切换行为。
- 关闭确认框、设置界面阻止该切换；Ctrl/Logo+Alt+F 不当作单独 Alt+F。
- 保留 Windows 0.8.1/dev.6 程序、标签、ZIP，使用新目录交付。不修改用户配置或论文。
- 本轮 Windows 验收不代表 Linux/macOS、物理键盘/IME 或真实模型账户测试。
- 本轮不推送 GitHub；本地提交/备份与运行包分别记录。

## 验收标准

1. Shell、应用快捷键接管、透传及显式 Lumen 模式中，Alt+F 都能创建/收起/恢复浮窗。
2. 最大化的平铺或浮动窗格能退出最大化再切换；无平铺窗格时也能恢复隐藏浮窗。
3. 隐藏/恢复不新增多余会话，不改变存活会话 ID/PID，图片恢复显示；焦点回到可见窗格。
4. 对话框、额外修饰键与 Ctrl+P 模式覆盖通过；使用真实 Lcode/ConPTY/wgpu 截图验证。
5. 最终 Windows 包通过既有回归及 Rust/Clippy；独立 ZIP 逐文件校验，旧发行物保留。
6. 记录失败、验证范围与备份，不把内部按键事件当作物理键盘验收。
