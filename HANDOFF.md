# HANDOFF — 界面显示清晰度

2026-12-01；fix/display-clarity；Windows 0.9.0-dev.11；起点 011792113106。
实现及 Windows 包验证见 D1–D3（本次未重跑）；后续源码上传见 docs/ICED_0.9.0_DEV11_GITHUB_BACKUP.md。最终远端提交和本地完整备份/恢复索引 ../../work/clarity-github-backup-20261201/final.json，接手再检查实际 git status。

## 遗留问题与下一步

1. 优先修复 Lcode 复用官方服务后的异常重连所有权：初次 autostart=false 并未限制 managedService.reconnect/restart。只在隔离服务故障夹具中复现，不能在用户实际数据库上做破坏性重启实验。之前 OpenCode 的直接故障是 SQLite disk I/O error + 服务持续500，具体触发者未证实；当前已恢复。
2. 如用户仍认为文字模糊，用其实际显示器、字体、系统缩放和 1:1 截图复现；当前改动不是实现 ClearType。本轮实际 monitorScale=1，应用缩放四档；其他物理 DPI 和跨显示器未验证。
3. 高倍缩放的位图/公式仍受原始采样分辨率约束；本轮没有增加其分辨率。不要为锐化破坏透明度、颜色或公式基线。
4. 保留 v1/v2/v3 兼容、Kitty/SIXEL 生命周期区分；Neovim RPC、多端验证和 core/media 进一步解耦仍是后续任务。

## 恢复与直接启动

项目根目录：C:/Users/DengYongjie/Documents/Codex/2026-10-15/ze/outputs/lumen-terminal。
运行完整目录 ../Lumen-Iced-0.9.0-dev.11-windows-x64 下的 Lumen-Iced.exe。旧版不覆盖。
所有新证据在 ../../work/clarity-*；ZIP 包内附 test-evidence；原始运行包身份从 clarity-final-identity.json 读取，本次完整备份从 clarity-github-backup-20261201/final.json 读取。
私人 OpenCode 恢复备份位于 work/opencode-service-recovery-20261201，禁止加入 Git 或运行包。

## 下一位 Agent 可直接使用的启动提示词

> 在上述 lumen-terminal 仓库继续。先读 TASK/STATUS/EVIDENCE/HANDOFF，核验 git branch/status/log、work/clarity-final-identity.json 与 work/clarity-github-backup-20261201/final.json。源码分支和八个 dev.4–dev.11 标签已远端读回；Windows 运行包按用户明确要求只本地备份，未上传附件。main/旧标签不移动。
> 当前分支 fix/display-clarity、版本 0.9.0-dev.11。显示层恢复 Iced 的 web-colors/crisp，并以 monitor_scale × display_scale 对齐终端字形原点；9×20 字符格和14px字号不变。shared display-metrics.json 不要分叉。
> 保留所有旧发行物、用户字体设置、论文及账号。用户的字体曾设为 FZYaoTi、应用缩放120%；本轮没有改动。优先按用户新要求继续，不自动迁移架构。
> PowerShell 先设 RUSTUP_TOOLCHAIN=stable、CARGO_NET_OFFLINE=true、CARGO_INCREMENTAL=0、CARGO_TARGET_DIR=(Resolve-Path native/target).Path、TEMP/TMP=(Resolve-Path ../../work/workspace-test-temp).Path。
> 运行 cargo fmt/check/test/clippy 及 node tools/check-architecture.mjs。截图以 --self-test + LUMEN_DISPLAY_CLARITY=1 进入四档清晰度夹具；完整GUI smoke 时必须清掉该变量。
> package.mjs 参数是 OLD_RUNTIME NEW_DIRECTORY EXE PLUGINS OPENCODE_EXE NOTICES。用0.8.1作种子，plugins在../../work/iced03-plugins，OpenCode仍为临时上游 packages/cli/lumen-refactor-dist 的2.4.3-lumen.4；构建来源 ../../work/render-boundaries-notices。不得覆写已有目标。
> 临时上游 ../../work/opencode-4e517ca4987fd57daffef1b47dd16c31c165b114，Bun ../../work/bun144/bun-windows-x64/bun.exe；已有依赖不重装。test-opencode.mjs 的媒体目录先创建。
> 新 GUI/worker 二进制必须重新验证，不复用不匹配的hash。Lcode 所有测试显式隔离 XDG/数据/状态/缓存/临时路径，只使用本机fixture；不要用用户真实服务测试失联重启。所需网络权限在新会话可能要重新申请。
> 当前完整通过证据是 clarity-gui、clarity-after、clarity-lcode、clarity-shared、clarity-adapter-r2、clarity-corpus。第一次clarity-adapter和clarity-package是失败日志。
> platforms/windows/verify.mjs 校验完整回归及清晰度证据，seal.mjs 封包，再运行 ../../work/verify-editor-archive.ps1。最终源码backup-source.mjs须工作区干净；独立恢复并fsck。
> 其他平台、其他物理DPI、OS键鼠/IME、真实模型和Neovim RPC均不得写成已完成。更新四文档并保留失败证据。
