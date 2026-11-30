# HANDOFF — Windows Alt+F 修复

2026-11-30，0.9.0-dev.7，feature/pane-opencode-tui。
当前：120 项 Rust、134 项 GUI、20 项 Lcode、70 次组件检查及 36 组公式语料通过；dev.7 ZIP 的 9466 个载荷逐项核验通过。
源码实现已提交并独立恢复验证；最终文档、版本标签、完整备份与干净 Git 状态索引见 ../../work/altf-final-identity.json。
不要使用下方保留的 dev.6 Q 系列历史结果代替 dev.7 验收。

## 实现和遗留项

- apps/lumen-desktop/src/app.rs：Alt+F 在 application_keys/locked 分支之前分发，仅保留 Alt（可带 Shift），
  排除 Ctrl/Logo，关闭确认框和设置优先；Alt+F 重置临时 mode。ToggleFloats 清除 zoom，避免隐藏后仍显示最大化浮窗。
- Alt+F 是保留键，包括透传模式；只隐藏/恢复，不终止应用。Ctrl+P 仍由 Lcode 使用，Ctrl+G 切换其他窗格快捷键。
- apps/lumen-desktop/src/acceptance/lcode.rs 新增 50–53 阶段：真实 Lcode 浮窗最大化、Alt+F 收起、恢复，记录两张截图。
- 保持现有 Lcode 当前窗格 TUI 交互，不恢复独立侧栏或顶层聊天模式。
- 完整 LaTeX 宏包、array 列样式、嵌套 Markdown、部分图片/文本选择、上游退出 finalizer、真实输入/多屏 DPI 等仍是既有缺口。
- Linux/macOS 必须独立测试；本轮只验证 Windows。

## 下一步和可直接执行的提示词

> 在 C:/Users/DengYongjie/Documents/Codex/2026-10-15/ze/outputs/lumen-terminal 继续。
> 先读 TASK.md、STATUS.md、EVIDENCE.md、HANDOFF.md，检查 git status、分支和标签；按 A 系列和 final-identity.json 核对 dev.7 交付。当前任务已完成，后续新改动须重新选择相应验证。
> 用户反馈 Alt+F 无法收起浮窗；App::key 和 ToggleFloats 已修复，按上述行为维护，不把收起变成终止进程。
> 本轮程序目录 ../Lumen-Iced-0.9.0-dev.7-windows-x64，GUI 证据 ../../work/altf-lcode 和 ../../work/altf-regression，
> 适配器 ../../work/altf-adapter，公式语料 ../../work/altf-corpus；查看实际 result.json/verification.json，不以进程启动当作通过。
> PowerShell 设置 RUSTUP_TOOLCHAIN=stable、CARGO_NET_OFFLINE=true、CARGO_TARGET_DIR=(Resolve-Path native/target).Path，
> TEMP/TMP=(Resolve-Path ../../work/workspace-test-temp).Path，CARGO_INCREMENTAL=0。
> 平台入口 platforms/windows/package.mjs、smoke.mjs、lcode-smoke.mjs、verify.mjs、seal.mjs；verify 指定
> LUMEN_LCODE_EVIDENCE、LUMEN_LCODE_ADAPTER_EVIDENCE、LUMEN_RICH_EVIDENCE 为上述绝对目录。
> 测试上游必须隔离 XDG，使用本地 fixture，不能动个人账户或会话。上游仍固定 commit 4e517ca4987fd57daffef1b47dd16c31c165b114，
> Bun 1.4.4 路径 ../../work/bun144/bun-windows-x64；本轮未修改/重建上游 OpenCode，只更新本仓库原生程序。
> 所有验收通过后 seal，使用 ../../work/verify-editor-archive.ps1 核验 ZIP；本地 Git 提交和源码 bundle 独立记录。
> 保留 dev.6 r5 和 Windows 0.8.1 所有文件/标签，不覆盖用户配置和论文。本轮没有 GitHub 推送要求。
> 版本和备份记录见 A4 与 ../../work/altf-final-identity.json；若出现新的未提交文件，先确认来源，不执行 reset/clean。

## 仓库外资产

../../work 包含本轮日志、隔离 GUI 数据、上游源与依赖；../ 下是各版本便携目录/ZIP，../backups 是源码备份。
Git bundle 不含运行资产；运行包单独逐文件校验。物理键鼠/IME、真实模型账户和非 Windows 桌面不属于内部事件测试。
