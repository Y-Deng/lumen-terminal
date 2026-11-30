# STATUS — 全宽原生 OpenCode 客户端

## 当前状态（2026-11-30，N 系列证据）

- 已实现：全宽原生消息区和输入框，TUI 风格命令、历史输入、发送/换行、鼠标滚动、复制原文、会话选择。
  模型/代理选择、中断、显式权限确认和基本表单回答；新入口 `Lumen-OpenCode.cmd` / `--opencode`。
- 已验证：本地模拟模型经真实 OpenCode 2.4.3 的完整收发、幂等重试、基本问答、权限拒绝、中断；
  原生输入事件到富文本排版。Windows release 构建和严格 Clippy 通过（N1–N2）。
- 已验证：最终 r3 的 136 项 Windows 窗口检查、110 项 Rust 测试、Clippy、Lua/LazyVim、
  60 个终端启动/退出和原生 OpenCode 接口回归全部通过（N3）。r1/r2 失败证据保留。
- 已交付准备：r3 ZIP 已封包，8690 个文件哈希全部匹配，额外文件 0（N4）。本轮功能开发与验收已完成。
- 已知边界：回复文本块完成后刷新；逐字 SSE 未实现。基本表单支持字符串/布尔/数字/逗号多选，
  复杂条件字段、完整工具输出、附件、历史分页、富文本逐字选择、全部 OpenCode 命令未实现。
- 未验证：真实模型账号、物理键盘/鼠标与中文 IME；本轮 Linux/macOS。没有远程推送。
- 已提交代码 `a34d5c9`，本地源码 ZIP/Git bundle 已恢复核验，稳定标签和旧 EXE 哈希保持一致（N5）。
  最终文档提交、标签、工作区状态和独立恢复检查以 N5 指向的外部收尾报告为准。
- 当前无产品实现阻塞；上述 SSE/附件/复杂表单属于明确保留的后续工作，不能宣称已实现。

---

# 历史状态 — dev.3（下文不是当前交付结论）

## 当前进度（2026-11-30）

- 已实现：标题混排公式、安装字体选择和持久化、Neovim 字体变更通知与缓存失效；
  OpenCode v2 只读会话接口、右侧回复预览、定时同步、原文复制、错误回退和块复用。
- 已验证：最终 r5 包 136 项窗口检查、104 项 Rust 测试、Clippy、完整 Lua/LazyVim、
  release 构建和架构边界；真实 OpenCode 2.4.3 隔离服务的只读回复读取；
  Neovim 标题/字体与右侧预览截图已人工检查（EVIDENCE R4）。
- 已封包：r5 ZIP 的 8,688 个清单文件哈希全部匹配，无额外文件；源码检查点
  `1f20edf` 的 ZIP/bundle 已核验并恢复，通过严格 fsck（EVIDENCE R5）。
- 进行中/阻塞：本轮功能与自动化交付无剩余阻塞；下列人工/平台验证不在已完成范围。
- 未验证：物理键鼠、中文 IME、真实模型逐 token 推送；OpenCode v1、远程服务；Linux/macOS。
- 支持边界：最近 30 个会话，手动选择与 TUI 相同的会话，最新助手文本回复；
  64 KiB / 256 块限制；复杂嵌套 Markdown、HTML、回复内图片与图表语言未实现。
- 本轮没有推送到 GitHub。旧版继续保留；本地发行包、日志与源码备份范围见 R5。
- 验收发现并修复：批量启动阻塞初始 ConPTY 握手，迟到回复被当作 F3 导致首字符丢失；
  改为后台处理启动握手。最终版本 5 轮共 60 个终端首命令及清理通过（EVIDENCE R3–R4）。

以下为历史状态，本轮结果以 R 编号证据为准。

# 历史：Windows 显示与操作修复

## 当前进度（2026-11-16）

- 已实现：统一 PNG/PDF/GIF 预览控制、关闭返回缓冲区、保留 Space leader、默认行号；
  Markdown 标题和竖线表格原生渲染；界面/内容统一缩放、鼠标设置栏、点击/拖动/释放协议。
- 已验证：最终 r4 包 133 项真实窗口检查、100 项 Rust 测试、Clippy、完整 Lua/LazyVim、
  新增 Neovim 显示/预览回归和架构检查全部通过，smoke/verify 均退出 0（EVIDENCE W3）。
- 已封包：ZIP 内 8682 个清单文件 SHA-256 全部匹配，无额外文件；本地代码 bundle
  已恢复并通过 `git fsck --full --strict`（EVIDENCE W4）。本轮实现及自动化验收结束。
- 已修复测试发现的回归：侧栏切换时强制重置行号造成公式位移；非整数缩放背景网格缝隙。
- 未验证：物理键鼠、中文 IME；本轮 Linux/macOS 运行。Markdown 嵌套样式非完整浏览器实现。
- 旧 0.8.1 EXE 哈希与历史记录一致。代码已本地提交 `051dde4`，本轮未推送 GitHub。

以下为 2026-11-02 历史重构状态，本轮未重跑其 Linux/macOS CI。

# 历史：共享 workspace 重构

日期：2026-11-02。状态以 [EVIDENCE](EVIDENCE.md) 的真实结果为准。

## 已完成并验证

- 四包 workspace 与统一依赖锁；核心无 Iced/wgpu/Tauri 依赖；活动 Rust 源码无
  legacy 引用。依赖边界检查通过。
- Windows 全目标 check、98 项 Rust 测试、Clippy `-D warnings`、release 构建通过。
- 以既有第三方 runtime 为种子，在新目录生成开发测试包；旧发行目录未写入。
- E5 的第二轮 Windows 测试包已通过 129 项图形回归、Lua/LazyVim 及 shell 退出检查。
- 已在三个 target 上检查 Cargo 依赖选择；Windows、Linux x86_64、Apple Silicon 使用
  相同的四个 workspace 包，各自选择平台后端（E3）。
- E6 代码检查点已经推送、已做源码/全引用 bundle 备份并从中恢复。E7 的 Windows
  运行时路径修复也已推送；独立放置的测试程序现在能从显式运行时启动 ConPTY。
- E7 最终程序在与运行时分离的目录中通过 129 项 GUI 检查。最终包的 8,582 个文件
  全量 SHA-256 核对通过；98 项 Rust 测试、Clippy、Lua/LazyVim 均通过。

## 进行中

- 本轮仓库结构调整和 Windows 验收已结束。后续 Linux 与 macOS 工作见下列缺口。

## 未实现、未验证与阻塞

- PR #2 的 Ubuntu 24.04 和 macOS 26 arm64 CI 已通过工作区全目标编译检查，分别通过 100 和 96 项 Rust 测试。
  两端的发行包和桌面交互验收仍待完成。[各平台检查记录](https://github.com/Y-Deng/lumen-terminal/pull/2/checks)
- 本机 `wsl.exe --list --quiet` 返回 `Wsl/E_ACCESSDENIED`，阻塞本次 WSL 验证。
- Linux 已导入旧分支的 session/pidfd、Poppler、运行时准备/打包代码；历史 0.7.7
  WSL 验收单独保留，不覆盖本次新核心和目录改造。
- 最新 GUI 自测目前明确仅支持 Windows；Linux/macOS 需要迁移测试交互，避免误跑 PowerShell。
- macOS PDF、完整后台进程清理、运行时捆绑、`.app`/签名公证和 IME/Retina 验收未完成。
- Windows 从纯源码起步的完整第三方运行时下载仍需完善；当前组包需要既有验证过的 runtime 种子。
- 不宣称 Kitty/SIXEL 全协议、所有 TUI、所有驱动或跨平台功能完全兼容。
