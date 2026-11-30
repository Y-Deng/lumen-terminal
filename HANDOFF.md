# HANDOFF — 当前窗格 OpenCode 富媒体 TUI

## 当前交付与遗留项

Windows dev.5 r2 与实际验收见 STATUS/EVIDENCE L1–L6。保留 Windows 0.8.1 和 dev.4 r3。
旧 dev.3 侧栏和 dev.4 全宽顶层聊天模式都不符合用户最新需求，不要按旧提示词恢复它们。
仅原版 OpenCode 自己的 Context/会话等侧栏保留；没有额外富文本预览栏。

优先顺序：

1. 先让用户用自己的模型验证真实工作流、物理快捷键与中文 IME；这些没有在本次假模型测试中完成。
2. 定位 OpenCode/Bun 正常 UI 结束后的全局 finalizer 等待，争取去掉 Windows 1.5 秒 Job 兜底；
   保持正在运行的 TUI 不受超时影响，不能为了快退出跳过会话持久化。
3. 扩展嵌套列表/引用、附件与行内图片，改进部分裁剪边缘、表格描边和富文本选择；新增实际渲染验收。
4. 重新验证干净机器的 pinned 依赖安装；当前 pnpm EPERM 后物化依赖的成功构建不是干净安装证明。
5. Linux/macOS 后续开发必须独立桌面验证，不能拿此 Windows 包的结果替代。

## 恢复环境与可直接执行的启动提示词

> 在 C:/Users/DengYongjie/Documents/Codex/2026-10-15/ze/outputs/lumen-terminal 继续 Lumen。
> 先检查 git status、当前分支和 TASK/STATUS/EVIDENCE/HANDOFF。分支 feature/pane-opencode-tui，
> 代码提交 64a93ba061a2c0802654d83c7170d0ecf942a7a5，版本 0.9.0-dev.5；最终文档 HEAD/标签/备份以 ../../work/lcode-final-identity.json
> 和 ../../work/lcode-backup-verification.json 为准。交付时预期 clean，必须重新检查而非假定。
> 最新需求是 Lumen 初始仍为终端；输入 lcode 在当前平铺/浮动 PTY 内打开保留原版界面、快捷键的
> OpenCode TUI，公式/图片/表格在回复原位置显示，/exit 回到同一 Shell。不要恢复顶层聊天模式或额外预览栏。
> 入口为 integrations/opencode/lumen-markdown.ts、tools/prepare-opencode.mjs、
> crates/lumen-platform/src/bin/lumen-opencode.rs、crates/lumen-media/src/rich.rs 和 bin/lumen-rich.rs；
> core.rs 负责混合 ANSI/Kitty 同步帧，widget.rs 负责图层/等比绘制，app.rs 负责当前应用键位透传。
> 上游固定 2.4.3 commit 4e517ca4987fd57daffef1b47dd16c31c165b114，临时源目录在
> ../../work/opencode-4e517ca4987fd57daffef1b47dd16c31c165b114。先读 integrations/opencode/BUILD.md
> 再操作；不要更新系统 OpenCode、写用户模型配置或用用户真实会话测试。
> PowerShell 设置 RUSTUP_TOOLCHAIN=stable、CARGO_TARGET_DIR 为本仓库 native/target，
> TEMP/TMP 为 ../../work/workspace-test-temp；Bun 1.4.4 在 ../../work/bun144/bun-windows-x64/bun.exe。
> Windows runtime 种子可用 ../Lumen-Iced-0.8.1-windows-x64，插件缓存 ../../work/iced03-plugins。
> 当前完整运行包 ../Lumen-Iced-0.9.0-dev.5-windows-x64-r2/Lumen-Iced.exe；不要只拷贝 EXE，需完整目录。
> 验证入口 platforms/windows/smoke.mjs、lcode-smoke.mjs、verify.mjs，新增组件测试 tools/test-opencode.mjs。
> 最终包经过 134 + 12 项真实窗口检查、111 项 Rust 测试、60 项重复适配器测试；
> 物理键鼠/IME、真实模型账户、Linux/macOS 未验证。上游全局清理未根治，当前正常 TUI 结束后由独立
> owned Job 兜底回收；有专门的子树回收测试。程序正常运行时没有退出超时。
> 每次封包用新目录，测试绑定 EXE/runtime/source hash，再 seal 和核验 ZIP。保留所有旧发行物、论文、配置。
> 源码 Git bundle 与运行 ZIP 是不同备份；本轮未推送 GitHub，新的远端发布按用户指示办理。

## 仓库外内容

../../work 中保留下载源、Bun、node_modules、失败/成功日志、隔离测试数据和备份恢复仓库，均不是 Git 源码。
../Lumen-Iced-* 为独立发行/候选目录；dev.5 r1 未验收，不能交付。最终交付只认 dev.5 r2 及其清单。
Git 工作树最终状态和备份范围以 L6 实际报告为准，不把被忽略的外部运行资产误写为已上传。
