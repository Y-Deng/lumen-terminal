# Lumen Terminal · Rune

Lumen 是一个支持多窗格、图像、PDF 和数学排版的原生终端。**`main` 以 [Rune](apps/lumen-rune/) 为桌面开发主线**。新功能从 `origin/main` 开分支，合并回 `main`。Iced 留作兼容和回归测试，旧版 Tauri 保存在 `legacy/`。

## 跨平台整合候选

`0.1.0-alpha.12.integration.1` 是基于 `main` 和 `rune-v0.1.0-alpha.12` 的本地开发构建，尚未发布。Windows 和 macOS 共享同一个 Rune 源码入口。平台实测、已知缺口及复现命令分别见 [STATUS](STATUS.md)、[EVIDENCE](EVIDENCE.md) 和 [HANDOFF](HANDOFF.md)。历史发行版仍按原标签查阅。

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

Rune 使用独立的 Cargo 工作区和 Rust 1.99.1。根工作区使用 Rust 1.91.1，默认构建四个共享库。两个前端共用同一份终端、媒体和平台代码。可单独执行 `npm run build:iced` 或 `npm run test:iced` 验证兼容版。

[贡献指南](CONTRIBUTING.md) · [架构](docs/ARCHITECTURE.md) · [Iced 使用说明](docs/USAGE.md) · [开发交接](HANDOFF.md)
