# HANDOFF — OpenCode 配置共享与深色界面

2026-11-30，feature/pane-opencode-tui，Windows 0.9.0-dev.8。
配置共享和两条 Lcode 路径已通过；全量验收、封包与版本备份状态以 STATUS/EVIDENCE 的 S 系列为准。

## 实现与遗留

- crates/lumen-platform/src/bin/lumen-opencode.rs 传递原始参数，不再强制 standalone。
- tools/prepare-opencode.mjs：发现已有服务、不因皮肤版本后缀替换；无服务时自有后端继承 service.env。
- 通道 latest、版本 2.4.3-lumen.3，共用 opencode.db、service.json 和 latest/tui；旧 lumen 数据不改写。
- apps/lumen-desktop/src/chrome.rs / app.rs 实现深色界面与覆盖式设置；Esc 在应用透传前处理设置。
- tests/opencode/config-parity.mjs 对实际编译 CLI、官方服务和会话验证；所有测试使用隔离 XDG 与本地模型。
- 仍有完整 LaTeX 宏包、嵌套 Markdown、图片文本拖选、上游退出 finalizer 和跨平台/物理输入验收等既有缺口。

## 下一位 Agent 可直接执行的提示词

> 在 C:/Users/DengYongjie/Documents/Codex/2026-10-15/ze/outputs/lumen-terminal 继续。先读四份根文档、git status、分支和标签，核对 S 系列实际日志，不沿用旧结果。
> 用户要 Lcode 共用 OpenCode 配置，界面为低饱和深色、紧凑标签和清晰浮窗边界；不要恢复侧栏/独立聊天页。
> 起点 dev.7/dacfe37a8064af77d30febf2a345b911b2446026；保留 Windows 0.8.1/dev.7 与用户数据，不做 reset/clean。
> PowerShell 设置 RUSTUP_TOOLCHAIN=stable、CARGO_NET_OFFLINE=true、CARGO_TARGET_DIR=(Resolve-Path native/target).Path、TEMP/TMP=(Resolve-Path ../../work/workspace-test-temp).Path、CARGO_INCREMENTAL=0。
> 上游 ../../work/opencode-4e517ca4987fd57daffef1b47dd16c31c165b114；Bun 1.4.4 在 ../../work/bun144/bun-windows-x64。构建 OPENCODE_CHANNEL=latest、OPENCODE_VERSION=2.4.3-lumen.3。不要重装已有上游依赖。
> 查看 ../../work/shared-ui-lcode-r2、shared-ui-shared-r3、shared-ui-regression-r2 的 result.json 和共享路径的 config-parity.json。
> verify 设置 LUMEN_LCODE_EVIDENCE、LUMEN_LCODE_SHARED_EVIDENCE、LUMEN_LCODE_ADAPTER_EVIDENCE、LUMEN_RICH_EVIDENCE 为实际通过目录；适配器 shared-ui-adapter，公式 shared-ui-corpus。
> 未通过先修复对应检查；源指纹和二进制变化要重新核验。全部通过才 seal，并运行 ../../work/verify-editor-archive.ps1。
> 更新四文档，独立记录 commit/tag、bundle 恢复和运行 ZIP。此次未要求 GitHub 推送。用户账户和日志不得用于测试或输出秘密。
> 新的未提交文件先确认来源；已有浮窗 Alt+F 为收起/恢复，不终止进程。其他系统必须独立测试。

## 仓库外资产

../../work 为测试和日志，../ 为各版本运行包，../backups 为源码备份；Git bundle 不包含运行资产。
当前源码未提交，最终身份记录将在 ../../work/shared-ui-final-identity.json 建立。
