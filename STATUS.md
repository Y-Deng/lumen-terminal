# STATUS — 共享 workspace 重构

日期：2026-11-02。状态以 [EVIDENCE](EVIDENCE.md) 的真实结果为准。

## 已完成并验证

- 四包 workspace 与统一依赖锁；核心无 Iced/wgpu/Tauri 依赖；活动 Rust 源码无
  legacy 引用。依赖边界检查通过。
- Windows 全目标 check、98 项 Rust 测试、Clippy `-D warnings`、release 构建通过。
- 以既有第三方 runtime 为种子，在新目录生成开发测试包；旧发行目录未写入。

## 进行中

- Windows 新运行包的实际 GUI 回归与完整 Lua/LazyVim 验证。
- 最终证据核验、版本检查点和可恢复源码备份。

## 未实现、未验证与阻塞

- 新 workspace 的 Linux/macOS 编译和实机运行未验证；三端 CI 是配置，不是通过记录。
- 本机 `wsl.exe --list --quiet` 返回 `Wsl/E_ACCESSDENIED`，阻塞本次 WSL 验证。
- Linux 已导入旧分支的 session/pidfd、Poppler、运行时准备/打包代码；历史 0.7.7
  WSL 验收单独保留，不覆盖本次新核心和目录改造。
- 最新 GUI 自测目前明确仅支持 Windows；Linux/macOS 需要迁移测试交互，避免误跑 PowerShell。
- macOS PDF、完整后台进程清理、运行时捆绑、`.app`/签名公证和 IME/Retina 验收未完成。
- Windows 从纯源码起步的完整第三方运行时下载仍需完善；当前组包需要既有验证过的 runtime 种子。
- 不宣称 Kitty/SIXEL 全协议、所有 TUI、所有驱动或跨平台功能完全兼容。
