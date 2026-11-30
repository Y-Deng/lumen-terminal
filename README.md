# Lumen — shared native terminal workspace

**`main` 是 Windows、macOS 和 Linux 的共同开发起点。** 本分支 `feature/native-opencode` 为 Windows `0.9.0-dev.4`：OpenCode 使用全宽原生对话界面，提供终端式输入和命令，公式、表格、标题和代码直接显示在消息中。双击 `Lumen-OpenCode.cmd` 进入，`Ctrl + Shift + R` 切回原有终端。用法和边界见 [USAGE](docs/USAGE.md)，实际验收见 [STATUS](STATUS.md) 与 [EVIDENCE](EVIDENCE.md)。Windows 0.8.1 稳定源码及 dev.2/dev.3 包继续保留。本轮没有推送此分支。

## 各平台验证状态

当前原生客户端适配 OpenCode 2.4.3 的 v2 API；发送、模型/代理选择、中断、权限确认和基本问题回答
已通过隔离服务及本地模拟模型测试。回复在文本块完成后更新，尚未接入逐字 SSE 流式。
Windows r3 已通过 136 项真实窗口检查、110 项 Rust 测试、Clippy、Lua/LazyVim 和 60 个终端启动/退出回归。
最终包及哈希见四份任务文档。物理键鼠、中文 IME、真实模型账户及本轮 Linux/macOS 未验证。

下表记录 2026-11-02 共享工作区的验收范围。Windows 桌面实测对应代码提交 `e3504c4`，各平台的 CI 结果见 [PR #2 检查记录](https://github.com/Y-Deng/lumen-terminal/pull/2/checks)。[Windows 测试记录](EVIDENCE.md)

| 平台 | 已验证 | 待验证或实现 |
| --- | --- | --- |
| Windows x64 | release 构建、98 项 Rust 测试、129 项 ConPTY/Iced 窗口检查和 Lua/LazyVim 验证通过。已覆盖公式、图片、PDF、浮窗和退出清理。 | 物理键盘和中文输入法仍待人工验收。 |
| Linux x86_64 | Ubuntu 24.04 CI 已通过工作区全目标编译检查和 100 项 Rust 测试，覆盖真实 PTY 和 Poppler PDF。旧版 0.7.7 在 WSL2/WSLg 上有[独立验收记录](docs/history/LINUX_0.7.7_SOURCE.md)。 | 共享工作区的发行包及 X11、Wayland 桌面验收待完成。 |
| macOS（Apple Silicon） | macOS 26 arm64 CI 已通过工作区全目标编译检查和 96 项 Rust 测试。 | 实际桌面交互待验证。PDF 后端、后台进程清理和 `.app` 打包待完成。 |

四个 Cargo 包共享一份核心实现和锁文件：

| 目录 | 职责 |
| --- | --- |
| `apps/lumen-desktop` | 三端共用的 Iced 界面、事件和 GPU 绘制适配 |
| `crates/lumen-core` | 终端网格、Kitty/SIXEL、动画、公式定位、分屏布局；不依赖 Iced/wgpu |
| `crates/lumen-media` | 公式/图片/GIF、缓存格式和独立解码进程 |
| `crates/lumen-platform` | Windows/Linux/macOS 系统能力与工具启动器 |
| `integrations`、`tests/neovim` | 三端共用的 Neovim/Yazi 集成和编辑器回归 |
| `platforms/windows`、`linux`、`macos` | 各平台构建、打包、验收入口和缺口 |
| `legacy/tauri` | 旧 Tauri 归档，不参与当前 workspace 构建 |

```sh
cargo build --workspace --locked
cargo test --workspace --locked
cargo run -p lumen-iced -- --runtime-dir /absolute/path/to/matching-runtime
node tools/check-architecture.mjs
```

运行需要完整且与目标系统匹配的第三方运行时；单独编译 GUI 不会自动下载 Neovim/Yazi。
Windows 入口见 [Windows 开发](platforms/windows/README.md)，其他平台见
[Linux](platforms/linux/README.md) 和 [macOS](platforms/macos/README.md)。

[架构与依赖边界](docs/ARCHITECTURE.md) · [贡献约定](CONTRIBUTING.md) ·
[实际验证状态](STATUS.md) · [证据](EVIDENCE.md) · [后续开发交接](HANDOFF.md)

已有用户快捷键与功能说明见 [使用说明](docs/USAGE.md)。旧路径 `native/` 的历史记录可按
[目录迁移表](docs/ARCHITECTURE.md) 查找；旧版本可从不可变标签恢复。
