# Lumen — shared native terminal workspace

Windows 开发预览 `0.9.0-dev.20` 改为在收到终端输出或预览解码结果时唤醒界面。连续文字复用排版结果，图片进入滚动历史后不再逐字符重建切片列表。测试方法见 [性能回归](docs/USAGE.md#性能回归)。

Windows 开发预览 `0.9.0-dev.19` 在 Shell 中加入了 `lumen demo`、`lumen show` 和管道绘图。按 `Ctrl+Shift+O` 可以在当前窗格选择公式、表格或图片，在原位放大、复制源码、保存预览或送往 Lcode 和 Neovim。
Python 和 C++ 示例见 [render.py](examples/render.py) 和 [render.cpp](examples/render.cpp)。传输格式和资源上限见 [对象接口](docs/OBJECTS.md)。
Windows 发行使用按哈希锁定的 Neovim、ConPTY、Yazi 和 MIME 插件输入，包清单记录源码提交和文件哈希。
制作方法见 [Windows 开发](platforms/windows/README.md)，用户操作见 [使用说明](docs/USAGE.md)。

**2026-12-01：在另一台 Mac 开发，请克隆 `feature/macos-dev` 分支。**
当时交接基于 Windows `0.9.0-dev.15`，固定检查点为
`macos-dev-base-2026-12-01`；`main` 仍是较早的共享工作区版本，尚未合入后续迭代。
见 [Mac 开发启动](platforms/macos/README.md) 和 [交接提示词](HANDOFF.md)。
**当前 macOS 版本未完成编译/桌面验证和运行包组装，没有已交付的 Mac 程序。**

当前功能代码保留 `fix/lcode-alt-n` 的 Windows `0.9.0-dev.15`：修复 Lcode 中 `Alt+N` 被捕获，
现在可直接新建平铺/浮动终端，保留原进程和草稿，无需先按 Ctrl+G。
继续保留 dev.14：含行内公式的 Lcode 段落
改用原生文字排版，仅公式使用高密度图片，按实际墨迹边界和基线预留高度。
包含列表、引用和标题；不再将整段正文栅格化。继续保留 dev.13 的
`Ctrl+T` 后按 `h/l` 切换工作区、浮窗编辑器联动与临时目录发现修复。
在 Neovim 选择内容后，
按 `<leader>coc` 将文件路径、行列和未保存快照追加到同目录 Lcode 草稿，再自行输入问题并发送。
保留 dev.11 的清晰度改进、Iced、终端内核及原有操作方式。
输入 `lcode` 仍在当前窗格运行 OpenCode TUI，富媒体在回复原位置显示，退出返回 Shell。
Windows 0.8.1 稳定版、dev.14 及其他旧发行物保留；当前进度和验证结果以
[STATUS](STATUS.md) 和 [EVIDENCE](EVIDENCE.md) 为准。
本轮不包含 Neovim 原生 UI/RPC 迁移，也不代表所有图片定位问题都已解决。
只在 Windows x64 验证；Linux/macOS、真实模型账户和物理键鼠/IME 不在本轮验收范围。

## 各平台验证状态（下表为历史结果，本轮未重跑其他平台）

下表记录 2026-11-02 共享工作区的验收范围。Windows 桌面实测对应代码提交 `e3504c4`，各平台的 CI 结果见 [PR #2 检查记录](https://github.com/Y-Deng/lumen-terminal/pull/2/checks)。[Windows 测试记录](EVIDENCE.md)

| 平台 | 已验证 | 待验证或实现 |
| --- | --- | --- |
| Windows x64 | release 构建、98 项 Rust 测试、129 项 ConPTY/Iced 窗口检查和 Lua/LazyVim 验证通过。已覆盖公式、图片、PDF、浮窗和退出清理。 | 物理键盘和中文输入法仍待人工验收。 |
| Linux x86_64 | Ubuntu 24.04 CI 已通过工作区全目标编译检查和 100 项 Rust 测试，覆盖真实 PTY 和 Poppler PDF。旧版 0.7.7 在 WSL2/WSLg 上有[独立验收记录](docs/history/LINUX_0.7.7_SOURCE.md)。 | 共享工作区的发行包及 X11、Wayland 桌面验收待完成。 |
| macOS（Apple Silicon） | macOS 26 arm64 CI 已通过工作区全目标编译检查和 96 项 Rust 测试。 | 实际桌面交互待验证。PDF 后端、后台进程清理和 `.app` 打包待完成。 |

五个 Cargo 包共享一份核心实现和锁文件：

| 目录 | 职责 |
| --- | --- |
| `apps/lumen-desktop` | 三端共用的 Iced 界面、事件和 GPU 绘制适配 |
| `crates/lumen-protocol` | 逻辑字符格、基线、栅格密度和应用控制消息的轻量共享契约 |
| `crates/lumen-core` | 终端网格、Kitty/SIXEL、动画、公式定位、分屏布局；不依赖 Iced/wgpu |
| `crates/lumen-media` | 公式/图片/GIF、缓存格式和独立解码进程 |
| `crates/lumen-platform` | Windows/Linux/macOS 系统能力与工具启动器 |
| `integrations`、`tests/neovim` | 三端共用的 Neovim/Yazi 集成和编辑器回归 |
| `platforms/windows`、`linux`、`macos` | 各平台构建、打包、验收入口和缺口 |

旧 Tauri 代码在 `deprecated-tauri` 分支。两份归档的原目录树保存在
`macos-dev-base-2026-12-01` 标签下，可用 `git archive --format=zip -o lumen-legacy.zip macos-dev-base-2026-12-01 legacy` 导出。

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
