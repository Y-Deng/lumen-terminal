# HANDOFF — Lcode 标签切换与浮窗联动修复

2026-12-01；fix/lcode-tabs-and-discovery；Windows 0.9.0-dev.13。当前验证范围见 STATUS 和 EVIDENCE 的 F 系列；N 及更早记录为历史。

## 实现与边界

integrations/nvim/lcode.lua 的扫描上限现在只计 Lumen 候选目录；进程 EPERM 配合新鲜心跳继续发现，ESRCH 拒绝。协议、nonce inbox、ack、64KiB 限额和原生 PromptRef 均不变。apps/lumen-desktop/src/app.rs 将 Ctrl+T 标签模式置于应用按键捕获判断前，设置/确认弹窗仍优先，Ctrl+P 继续进入原 TUI。

真实验收由 tests/neovim/nvim_lcode_pane.lua 在随包 LazyVim 的真实窗格准备未保存的隔离文件；acceptance/lcode.rs 输入实际 Visual 映射键。editor-live.mjs 只读取真实回执，lcode-smoke.mjs 在隔离 Temp 创建 4200 个无关文件。Noice 警告包含夹具文件名，不能用宽泛的 lcode 子串判断发送回执。

## 遗留与下一步

1. 本轮功能、正式运行包、本地提交/标签和可恢复备份已完成；接手先核对最终身份索引与实际Git状态，再按用户新的反馈继续。
2. 根据实际使用反馈测试项目根目录和物理键盘；不要读取或向用户现有 Lcode 发送测试信息。
3. 共享服务失联风险、Neovim UI/RPC 以及 Linux/macOS 后续另行验证。
4. 本轮不推送 GitHub；旧标签和稳定包不变。后续收到上传要求才推送分支/标签。

## 下一位 Agent 可直接执行的启动提示词

> 在 C:/Users/DengYongjie/Documents/Codex/2026-10-15/ze/outputs/lumen-terminal 接手。先读 TASK/STATUS/EVIDENCE/HANDOFF，运行 git status --short、git branch --show-current、git log -3；当前分支 fix/lcode-tabs-and-discovery，已交付 dev.13。核对 ../../work/lcode-fix-final-identity.json 和 lcode-fix-* 证据，不要用历史 dev.12 结果替代本轮验证。
> PowerShell 设置 RUSTUP_TOOLCHAIN=stable、CARGO_NET_OFFLINE=true、CARGO_INCREMENTAL=0、CARGO_TARGET_DIR=(Resolve-Path native/target).Path，TEMP/TMP=(Resolve-Path ../../work/workspace-test-temp).Path。
> 生产改动仅目标发现和 Ctrl+T 路由；不要改用户论文、真实 OpenCode 服务或配置。Ctrl+T 后 h/l 切标签；Neovim Visual Space c o c 追加同目录 Lcode 草稿，不自动发送。
> 固定上游 ../../work/opencode-4e517ca4987fd57daffef1b47dd16c31c165b114；Bun ../../work/bun144/bun-windows-x64/bun.exe；复用 skin 2.4.3-lumen.5，packages/cli/lumen-context-dist/cli-windows-x64/bin/opencode.exe，构建来源 ../../work/context-notices。本轮未改 TypeScript 生产代码，未声称 fresh install 通过。
> 证据：lcode-fix-own-r3（29），lcode-fix-shared（29+6），lcode-fix-gui（138 GUI/128 Rust、Clippy、Lua/LazyVim、60次启动），lcode-fix-clarity（4），lcode-fix-adapter（70+40），lcode-fix-corpus（36），lcode-fix-discovery-final（14）。以上最终结果均exit0。失败 r1/r2 stage60：Noice 警告被测试夹具误认，真实发送成功但整轮失败。
> lcode-smoke.mjs EXE RUNTIME NEW_EVIDENCE [OFFICIAL_EXE] 仅使用隔离 XDG/config/data/state/cache/temp 与本机 provider。官方 EXE：C:/Users/DengYongjie/AppData/Roaming/npm/node_modules/@opencode/cli/node_modules/@opencode/cli-windows-x64/bin/opencode.exe。
> verify.mjs 需要 LUMEN_LCODE_EVIDENCE、LUMEN_LCODE_SHARED_EVIDENCE、LUMEN_LCODE_ADAPTER_EVIDENCE、LUMEN_RICH_EVIDENCE、LUMEN_CLARITY_EVIDENCE 指向本轮证据。最终包 ../Lumen-Iced-0.9.0-dev.13-windows-x64；ZIP逐文件9579项通过，报告../../work/lcode-fix-archive-verification.json。candidate不能直接交付。若后续代码再改，使用seed0.8.1、plugins ../../work/iced03-plugins执行package.mjs到新目录；重新验证后seal，禁止覆盖本轮或旧版包。
> 本地修复提交6ff4244d3c7defe974124440b9223daf394fafa8、注释标签iced-v0.9.0-dev.13，源码备份/恢复见F7；纯文档后续提交和额外备份见最终身份JSON。交付时工作区是否干净以该记录和实际git status为准。本轮未推送GitHub；0.8.1、dev.11、dev.12均保留；不要移动已有标签或覆写发行物。
