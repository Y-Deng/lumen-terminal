# Lumen — shared native terminal workspace

**`main` 是 Windows、macOS 和 Linux 的共同开发起点。** 当前开发版本为 `0.9.0-dev.1`。开发平台功能时，从 `origin/main` 创建短期分支。Windows 0.8.1 稳定版的源码可从标签 [`iced-v0.8.1`](https://github.com/Y-Deng/lumen-terminal/tree/iced-v0.8.1) 获取。

## 各平台验证状态

下表记录共享工作区的验收范围。macOS 本机验收日期为 2026-11-04。Windows 桌面实测对应代码提交 `e3504c4`，各平台的 CI 结果见 [PR #2 检查记录](https://github.com/Y-Deng/lumen-terminal/pull/2/checks)。[Windows 测试记录](EVIDENCE.md)

| 平台 | 已验证 | 待验证或实现 |
| --- | --- | --- |
| Windows x64 | release 构建、98 项 Rust 测试、129 项 ConPTY/Iced 窗口检查和 Lua/LazyVim 验证通过。已覆盖公式、图片、PDF、浮窗和退出清理。 | 物理键盘和中文输入法仍待人工验收。 |
| Linux x86_64 | Ubuntu 24.04 CI 已通过工作区全目标编译检查和 100 项 Rust 测试，覆盖真实 PTY 和 Poppler PDF。旧版 0.7.7 在 WSL2/WSLg 上有[独立验收记录](docs/history/LINUX_0.7.7_SOURCE.md)。 | 共享工作区的发行包及 X11、Wayland 桌面验收待完成。 |
| macOS（Apple Silicon） | macOS 27.0.1 真机通过 101 项 Rust 测试及中文命令和文件名显示检查。本地签名的 `.app` 已验证 PDF 翻页、公式、分屏 Yazi、隔离启动器和进程清理。[构建与启动](platforms/macos/README.md) | Intel 真机、物理键盘/中文 IME、多显示器缩放和发行公证。 |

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

macOS 可在仓库根目录运行 `python3.12 platforms/macos/package.py` 生成包含运行时的 `dist/Lumen.app`。
直接运行 Cargo 构建的 GUI 需要完整且与目标系统匹配的第三方运行时；单独编译 GUI 不会自动下载 Neovim/Yazi。
Windows 入口见 [Windows 开发](platforms/windows/README.md)，其他平台见
[Linux](platforms/linux/README.md) 和 [macOS](platforms/macos/README.md)。

[架构与依赖边界](docs/ARCHITECTURE.md) · [贡献约定](CONTRIBUTING.md) ·
[实际验证状态](STATUS.md) · [证据](EVIDENCE.md) · [后续开发交接](HANDOFF.md)

已有用户快捷键与功能说明见 [使用说明](docs/USAGE.md)。旧路径 `native/` 的历史记录可按
[目录迁移表](docs/ARCHITECTURE.md) 查找；旧版本可从不可变标签恢复。
