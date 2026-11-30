# HANDOFF — OpenCode 配置共享与深色界面

2026-11-30，feature/pane-opencode-tui，Windows 0.9.0-dev.8。
已完成 Windows 验收与封包：120 项 Rust、134 项 GUI、两条 Lcode 路径各 22 项、6 项配置共享、70 次组件和 36 组公式通过；ZIP 的 9505 个载荷核验通过。以 S 系列和最终身份索引为准。

## 实现与遗留

- crates/lumen-platform/src/bin/lumen-opencode.rs 传递原始参数，不再强制 standalone。
- tools/prepare-opencode.mjs：发现已有服务、不因皮肤版本后缀替换；无服务时自有后端继承 service.env。
- 通道 latest、版本 2.4.3-lumen.3，共用 opencode.db、service.json 和 latest/tui；旧 lumen 数据不改写。
- apps/lumen-desktop/src/chrome.rs / app.rs 实现深色界面与覆盖式设置；Esc 在应用透传前处理设置。
- tests/opencode/config-parity.mjs 对实际编译 CLI、官方服务和会话验证；所有测试使用隔离 XDG 与本地模型。
- 仍有完整 LaTeX 宏包、嵌套 Markdown、图片文本拖选、上游退出 finalizer 和跨平台/物理输入验收等既有缺口。

## 下一位 Agent 可直接执行的提示词

本轮任务已完成；下一步按用户实际反馈迭代。物理键鼠/IME、真实账户、其他 OpenCode API 版本和跨平台桌面仍需独立验证。

> 在 C:/Users/DengYongjie/Documents/Codex/2026-10-15/ze/outputs/lumen-terminal 继续。先读四份根文档、git status、分支和标签，核对 S 系列实际日志，不沿用旧结果。
> 用户要 Lcode 共用 OpenCode 配置，界面为低饱和深色、紧凑标签和清晰浮窗边界；不要恢复侧栏/独立聊天页。
> 起点 dev.7/dacfe37a8064af77d30febf2a345b911b2446026；保留 Windows 0.8.1/dev.7 与用户数据，不做 reset/clean。
> 本轮交付 ../Lumen-Iced-0.9.0-dev.8-windows-x64，最终身份、标签和备份恢复见 ../../work/shared-ui-final-identity.json。先核对再开发，不重跑已完成任务充当新工作。
> PowerShell 设置 RUSTUP_TOOLCHAIN=stable、CARGO_NET_OFFLINE=true、CARGO_TARGET_DIR=(Resolve-Path native/target).Path、TEMP/TMP=(Resolve-Path ../../work/workspace-test-temp).Path、CARGO_INCREMENTAL=0。
> 上游 ../../work/opencode-4e517ca4987fd57daffef1b47dd16c31c165b114；Bun 1.4.4 在 ../../work/bun144/bun-windows-x64。构建 OPENCODE_CHANNEL=latest、OPENCODE_VERSION=2.4.3-lumen.3。不要重装已有上游依赖。
> 查看 ../../work/shared-ui-lcode-final、shared-ui-shared-final、shared-ui-regression-final 的 result.json 和共享路径的 config-parity.json。
> verify 设置 LUMEN_LCODE_EVIDENCE、LUMEN_LCODE_SHARED_EVIDENCE、LUMEN_LCODE_ADAPTER_EVIDENCE、LUMEN_RICH_EVIDENCE 为实际通过目录；适配器 shared-ui-adapter，公式 shared-ui-corpus。
> 未通过先修复对应检查；源指纹和二进制变化要重新核验。全部通过才 seal，并运行 ../../work/verify-editor-archive.ps1。
> 更新四文档，独立记录 commit/tag、bundle 恢复和运行 ZIP。此次未要求 GitHub 推送。用户账户和日志不得用于测试或输出秘密。
> 新的未提交文件先确认来源；已有浮窗 Alt+F 为收起/恢复，不终止进程。其他系统必须独立测试。

## 仓库外资产

../../work 为测试和日志，../ 为各版本运行包，../backups 为源码备份；Git bundle 不包含运行资产。
实现 checkpoint c15c5f7f29bf63e7b93463edec788ab126a36788 的源码备份已独立恢复通过（S5）。最终文档提交、标签和工作树状态以 ../../work/shared-ui-final-identity.json 及实际 git status 为准；若出现新改动，先确认来源。
