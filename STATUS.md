# STATUS — 共享 workspace 重构

更新于 2026-11-04。状态以 [EVIDENCE](EVIDENCE.md) 的真实结果为准。

## 已完成并验证

- macOS 27.0.1 arm64 在本机编译 release 并通过 101 项工作区测试、格式、Clippy 与架构检查。
  已打出包含离线运行时的本地签名应用，实际窗口验证 PDF 翻页、公式、分屏 Yazi 与退出清理。补充验证 Finder 启动时新窗格的 UTF-8 编码、中文命令、文件名和正文。已验证个人 zsh 配置优先选择 Homebrew 后，正常输入 `nvim` 仍能打开随包编辑器并显示 PDF 与公式。PDF 位图缩放已和独立渲染器的页面边界核对，见 E10–E13。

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
  当时两端尚未完成桌面验收。[各平台检查记录](https://github.com/Y-Deng/lumen-terminal/pull/2/checks)
- 本机 `wsl.exe --list --quiet` 返回 `Wsl/E_ACCESSDENIED`，阻塞本次 WSL 验证。
- Linux 已导入旧分支的 session/pidfd、Poppler、运行时准备/打包代码；历史 0.7.7
  WSL 验收单独保留，不覆盖本次新核心和目录改造。
- Linux 尚需迁移桌面测试。Windows 完整回归与 macOS 的桌面冒烟用例分别维护。
- macOS 待完成 Intel 真机验证、键盘/IME/多显示器验收和 Developer ID 签名、公证。
- Windows 从纯源码起步的完整第三方运行时下载仍需完善；当前组包需要既有验证过的 runtime 种子。
- 不宣称 Kitty/SIXEL 全协议、所有 TUI、所有驱动或跨平台功能完全兼容。
