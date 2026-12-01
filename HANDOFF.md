# HANDOFF — 显示与应用适配边界收敛

2026-12-01；refactor/render-boundaries；Windows 0.9.0-dev.10；起点 21053772dafe。
当前实现和运行包验证已完成（R1–R3）。实现 checkpoint 4b13493ae1981a2a45e69e8f60d502cde122f91b 已本地提交并独立恢复。
源码 checkpoint 核验时没有未提交或未跟踪文件；最终文档提交的状态、标签和备份见 ../../work/render-boundaries-final-identity.json，接手时重新检查 git status。
下一步按新需求开发，不重复已通过的本轮验证。

## 遗留问题与下一步

1. 保持当前行为；独立分支原型验证 Neovim UI/RPC + multigrid/extmark 位置事件，先比较侧栏、补全、禅模式和分屏，再决定是否迁移。
2. 私有 v3 的屏幕观察器与锚点仍保留，不能宣称所有错位已消除。v1/v2 位于 formula/legacy.rs，尚未删除。
3. core 仍依赖媒体库；进一步解耦资源加载/旧排版需要兼容性审计。不要为减少文件数合并 Kitty 与 SIXEL 生命周期。
4. OpenCode 公共插件目前不能替代所有段落/表格渲染；继续维护明确命名的补丁，保留上游界面、配置和进程所有权。
5. Linux/macOS 本轮未验证；macOS PDF/进程清理/打包等原缺口仍在，不把 Windows 成功写成三端完成。

## 恢复与验证入口

项目：C:/Users/DengYongjie/Documents/Codex/2026-10-15/ze/outputs/lumen-terminal。
程序：../Lumen-Iced-0.9.0-dev.10-windows-x64/Lumen-Iced.exe；必须保留完整目录，不能只复制 EXE。
包：同名 ZIP；核验报告 ../../work/render-boundaries-archive-verification.json，9510 个载荷通过。
实现源码备份：../backups/Lumen-source-4b13493ae198-2026-12-01T02-26-31-591Z；恢复报告 ../../work/render-boundaries-code-identity.json。
修改前备份 ../backups/Lumen-source-21053772dafe-2026-12-01T01-55-04-371Z 也保留。
最终包含文档提交的完整备份路径从 final-identity.json 读取；源码恢复验证不等于运行依赖重建。
测试、日志和临时上游在 ../../work；它们不自动包含在 Git 源码备份内。运行 ZIP 含 test-evidence。

## 下一位 Agent 可直接执行的启动提示词

> 在上述项目继续。先读 TASK/STATUS/EVIDENCE/HANDOFF，并实际检查分支、HEAD、标签与 git status；不要仅凭聊天宣称已推送。
> 本次保留 Iced/Alacritty/portable-pty，增加轻量 lumen-protocol；统一参数 integrations/display-metrics.json。
> preview_layout.rs 负责最终几何，widget.rs 只绘制。presentation.rs 保留旧 marker 兼容；新 launcher 发通用消息。
> 归档 legacy/opencode-api 不参与编译；旧协议在 formula/legacy.rs。不要恢复已弃用的顶层聊天模式。
> Windows 稳定 0.8.1、dev.9 与全部旧发行物不得覆盖或删除；不修改用户论文或全局模型配置。
> PowerShell 设置 RUSTUP_TOOLCHAIN=stable、CARGO_NET_OFFLINE=true、CARGO_INCREMENTAL=0，CARGO_TARGET_DIR=(Resolve-Path native/target).Path，TEMP/TMP=(Resolve-Path ../../work/workspace-test-temp).Path。
> 先按变更运行 cargo fmt/check/test/clippy、node tools/check-architecture.mjs 和 node --test tools/opencode/patches.test.mjs。
> OpenCode 临时源为 ../../work/opencode-4e517ca4987fd57daffef1b47dd16c31c165b114，Bun 在 ../../work/bun144/bun-windows-x64/bun.exe；先读 integrations/opencode/BUILD.md，不重装已可用依赖。
> 本次 build 输出 packages/cli/lumen-refactor-dist/cli-windows-x64/bin/opencode.exe，版本 2.4.3-lumen.4/latest，来源 ../../work/render-boundaries-notices/build.json。
> 先 --check 全部补丁再应用；新增构建输出目录必须解析并确认在临时上游之内，不覆盖旧目录。
> 当前通过证据：render-boundaries-gui、render-boundaries-lcode-r2、render-boundaries-shared、render-boundaries-adapter、render-boundaries-corpus；首次 render-boundaries-lcode 是失败记录。
> Lcode 测试需要连接 127.0.0.1。若 EACCES，申请网络权限后只用隔离本地模拟模型重跑，不修改真实账号；本会话已获授权不代表新会话自动继承。
> 包装入口 platforms/windows/package.mjs；用 0.8.1 运行包作种子、../../work/iced03-plugins、匹配新 EXE 和 OpenCode notices，输出全新目录。
> 新二进制要重新跑 smoke.mjs、lcode-smoke.mjs（自有后台及附官方 CLI 两条路径）、verify.mjs，再 seal.mjs 和 ../../work/verify-editor-archive.ps1。源/二进制指纹变化不得复用旧成功记录。
> 参考 EVIDENCE R2 设置四个 LUMEN_*_EVIDENCE 变量；保留失败日志并更新四文档，源码备份与运行 ZIP 分别核验。
> 物理键鼠/IME、用户原始文档、任意第三方插件、Linux/macOS 以及整个 OpenCode 上游类型检查没有本轮通过结论。
