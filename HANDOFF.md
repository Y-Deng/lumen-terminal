# HANDOFF — Lcode Alt+N 新建终端

2026-12-01；fix/lcode-alt-n；目标Windows 0.9.0-dev.15。先查STATUS与EVIDENCE的K系列，I等历史不替代本轮验收。

## 实现与边界

apps/lumen-desktop/src/app.rs将Alt+N移至capture_keys判断前，位于设置/关闭确认处理之后，拒绝Ctrl/Logo修饰，清除模式后调用现有NewPane。Workspace::insert决定平铺/浮窗；不改变普通Lcode快捷键、原进程或渲染。

新增2项Rust单测；acceptance/lcode_alt_n.rs在真实Lcode未发送草稿状态分别新建平铺/浮动shell，执行echo、exit，核对原草稿/进程恢复。标准Lcode流程增加5项检查；inline专项也经过该流程。verify/seal要求两种服务路径均有Alt+N证据。

## 下一步与遗留

构建/最终验证通过：Lcode两路径各34、inline20、GUI138、Rust131、Clippy/Lua/LazyVim。seal和ZIP逐文件9601项核验已通过（K4）；运行包已完成。旧包已保留；功能提交4648c8ed09e884c6d2b83687802543c51f23669a、标签iced-v0.9.0-dev.15及源码备份已保存并独立恢复/fsck通过（K5）。本轮已完成，后续按新反馈继续。没有GitHub推送授权；物理按键与跨平台仍另行验收。

## 可直接执行的启动提示词

> 在 C:/Users/DengYongjie/Documents/Codex/2026-10-15/ze/outputs/lumen-terminal 接手；先读四文档、git status --short、branch --show-current、log -3。当前fix/lcode-alt-n；开发0.9.0-dev.15，起点84f99c5；不要改用户真实OpenCode配置/服务、论文或已有窗口。
> PowerShell设RUSTUP_TOOLCHAIN=stable、CARGO_NET_OFFLINE=true、CARGO_INCREMENTAL=0、CARGO_TARGET_DIR=(Resolve-Path native/target).Path、TEMP/TMP=(Resolve-Path ../../work/workspace-test-temp).Path。Bun ../../work/bun144/bun-windows-x64/bun.exe，Node24.19.0，Rust1.91.1。
> 本轮仅改桌面键路由/提示与验收，不改OpenCode生产适配层。复用固定上游../../work/opencode-4e517ca4987fd57daffef1b47dd16c31c165b114/packages/cli/lumen-inline-dist-r2/cli-windows-x64/bin/opencode.exe，2.4.3-lumen.6；provenance ../../work/lcode-inline-notices-r1。不得改历史包/标签。
> 证据前缀../../work/lcode-alt-n-*：before-r2旧代码exit101；unit-r2新增2项exit0。build-r2最终exit0；own首轮11项后失败（小浮窗草稿开头滚出视口），验收恢复全尺寸后再核对两端。最终own-r2/shared-r2（各34）、inline-r2（20）、gui-r2（138）、clarity-r2（4）、verify（131 Rust与其他回归）已exit0，结果见K3。标准lcode-smoke预期34项，LUMEN_LCODE_INLINE_CHECK=1专项20项；正常验收取消该变量。只使用隔离XDG/Temp与本机provider。
> 正式新目录../Lumen-Iced-0.9.0-dev.15-windows-x64-r2由platforms/windows/package.mjs生成，输入seed0.8.1、native/target/release/lumen-iced.exe、../../work/iced03-plugins和上述skin/notices。禁止覆盖已有发行目录。
> 完整verify需LUMEN_LCODE_EVIDENCE、LUMEN_LCODE_SHARED_EVIDENCE、LUMEN_LCODE_ADAPTER_EVIDENCE、LUMEN_RICH_EVIDENCE、LUMEN_CLARITY_EVIDENCE、LUMEN_INLINE_EVIDENCE指向当前且哈希匹配的证据；参数最终EXE/运行时/GUI目录。seal后用../../work/verify-editor-archive.ps1核验所有ZIP载荷。四文档已记录完成结果；本地提交/标签/备份及独立恢复已完成，最终纯文档HEAD和补充备份见lcode-alt-n-final-identity.json。本轮不推送GitHub。

> 最终EXE SHA256=1bc0b45f0b84aaab8d06368b4474ad39f650d59f3cb5a7bb921062da6a68fb99；ZIP SHA256=5fb83350cec8a19747763cdf30b55349c9399e1b3cfeff5eecf60b4639c4192e。源码/提交/标签/本地备份最终身份见../../work/lcode-alt-n-final-identity.json，不覆盖旧包。
