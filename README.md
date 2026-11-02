# Lumen — shared native terminal workspace

**`main` 是 Windows、macOS 和 Linux 的共同开发起点。** 当前开发版本为 `0.9.0-dev.1`。开发平台功能时，从 `origin/main` 创建短期分支。Windows 0.8.1 稳定版的源码可从标签 [`iced-v0.8.1`](https://github.com/Y-Deng/lumen-terminal/tree/iced-v0.8.1) 获取。

## 各平台验证状态

下表记录 2026-11-02 共享工作区的验收范围。Windows 实测对应代码提交 `e3504c4`。[测试记录](EVIDENCE.md) · [后续 CI 运行](https://github.com/Y-Deng/lumen-terminal/actions/workflows/ci.yml)

| 平台 | 已验证 | 待验证或实现 |
| --- | --- | --- |
| Windows x64 | release 构建、98 项 Rust 测试、129 项 ConPTY/Iced 窗口检查和 Lua/LazyVim 验证通过。已覆盖公式、图片、PDF、浮窗和退出清理。 | 物理键盘和中文输入法仍待人工验收。 |
| Linux x86_64 | 已核对 Cargo 对 X11 和 Wayland 的依赖选择。旧版 0.7.7 在 WSL2/WSLg 上有[独立验收记录](docs/history/LINUX_0.7.7_SOURCE.md)。 | 共享工作区的目标机编译、打包和桌面运行待验证，重点是 PTY、Poppler PDF 与窗口退出清理。 |
| macOS（Apple Silicon） | 已核对 Cargo 对 macOS 后端的依赖选择。 | Mac 上的编译和桌面运行待验证。PDF 后端、后台进程清理和 `.app` 打包待完成。 |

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
