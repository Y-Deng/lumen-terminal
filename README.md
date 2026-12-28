# Lumen Terminal · Rune

Lumen 是一个支持多窗格、图像、PDF 和数学排版的原生终端。**[Rune](apps/lumen-rune/) 是唯一开发前端**，Windows、macOS 和 Linux 共用同一份前端源码。新功能和修复只维护 Rune、共享库及其集成。

**[Iced 开发版已弃用](apps/lumen-desktop/README.md)**，仅保留历史源码与手动回归。现有安装、用户配置和历史标签保持原样。旧版 Tauri 存放在 `legacy/`。

## 跨平台开发

Windows、macOS 和 Linux 统一从最新的 `origin/main` 创建短期开发分支，操作见[贡献指南](CONTRIBUTING.md)。`0.1.0-alpha.12.integration.1` 是开发标识，未发布新版本。Windows 已做本地验证，macOS 和 Linux 尚待原生桌面复验。验证范围、已知缺口及复现命令分别见 [STATUS](STATUS.md)、[EVIDENCE](EVIDENCE.md) 和 [HANDOFF](HANDOFF.md)。

在 Neovim 中，普通正文沿用编辑器网格。公式、已解析的引用、粗斜体及局部颜色可逐个展开查看源码。`:LumenProse` 只切换当前缓冲区的整段排版，分屏共享开关。Windows 的装配和测试见 [Rune 构建说明](apps/lumen-rune/README.md#源码复现)。

## 在 macOS 上体验

需要 Xcode Command Line Tools、Git、Node.js 22+、Python 3.12+ 和 rustup。首次构建会下载锁定的源码和运行文件。

```sh
rustup toolchain install 1.99.1 1.91.1
python3.12 platforms/macos/package.py
open "dist/Lumen Rune.app"
```

在新窗口中输入 `nvim 文件.pdf`，按 `n` 或 `p` 翻页。试用 Markdown 公式预览可打开 `nvim "$LUMEN_HOME/sample.md"`。应用随附 Neovim、Yazi 和排版工具。

- [macOS 打包、验收和常见问题](platforms/macos/README.md)
- [Linux x86_64 装配与待验证项](platforms/linux/README.md)
- [Windows Rune 使用与打包](apps/lumen-rune/README.md) · [性能与显示测试](apps/lumen-rune/BENCHMARK.md)
- [平台验证范围](STATUS.md) · [测试记录](EVIDENCE.md)

## 开发 Rune

在仓库根目录使用 Node.js 22+、Git、rustup 和平台编译工具。无需安装 npm 依赖。

```sh
npm run build
npm start
npm run check
npm test
```

`npm run build` 编译 Rune 和排版进程。`npm start` 启动开发窗口，完整的编辑器和文件管理器需要平台运行包。已有运行包时可用 `npm start -- --runtime-dir "/absolute/path/to/runtime"`。首次准备后可用 `node apps/lumen-rune/prepare.mjs --offline` 检查本地 Rune 源码。

Rune 使用独立的 Cargo 工作区和 Rust 1.99.1。根工作区使用 Rust 1.91.1，`cargo test --workspace --locked` 只覆盖四个共享库。日常构建、测试、打包和自动 CI 均无需 Iced 源码或运行包。需要对照旧行为时可手动运行 `npm run test:iced`。

[贡献指南](CONTRIBUTING.md) · [架构](docs/ARCHITECTURE.md) · [Rune 使用说明](apps/lumen-rune/README.md) · [开发交接](HANDOFF.md)
