# macOS 开发入口（2026-12-01）

当前是源码开发起点，**没有验证完成的 macOS 运行包**。基于 Windows 0.9.0-dev.15，在另一台 Mac 使用 feature/macos-dev；固定检查点标签 macos-dev-base-2026-12-01。main 尚未合入近期 Windows 迭代。

## 获取源码

```sh
git clone --branch feature/macos-dev git@github.com:Y-Deng/lumen-terminal.git
cd lumen-terminal
git status --short
git log -3 --oneline
git switch -c feature/macos-runtime
```

私有仓库需要本机 GitHub SSH 或 HTTPS 授权。HTTPS 地址为 https://github.com/Y-Deng/lumen-terminal.git。
不要在命令中嵌入 Token。严格从固定快照开始可改为：
`git switch -c feature/macos-runtime macos-dev-base-2026-12-01`。

## 环境与第一轮验证

准备 Xcode Command Line Tools、Rust/rustup、Node 22+。缺少命令行工具时执行
`xcode-select --install` 并完成安装；已有 rustup 时安装仓库锁定工具链：

```sh
rustup toolchain install 1.91.1 --profile minimal --component rustfmt --component clippy
sw_vers
uname -m
rustc -Vv
node --version
cargo check --workspace --all-targets --locked
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo build --workspace --release --locked
node tools/check-architecture.mjs
node --test tools/opencode/patches.test.mjs
```

这些是待在 Mac 执行的命令，不是本次已通过结果。Cargo 按 Cargo.lock 获取依赖；
不要复制 Windows target 缓存，不要在新机器设置离线模式。记录每条命令退出码和日志。
首先验证实际机器架构，再决定是否支持另一架构。

## 编译与完整启动的区别

Cargo 构建应用、工具启动器和媒体辅助程序，但不会下载或组装第三方运行时。
从 dev.18 起，基础 Shell 启动独立于 Neovim 和 Yazi。可先运行构建出的 `target/release/lumen-iced` 验收基础终端，再加入下述运行时验证工具集成。

目标开发运行时路径约定（组装流程尚待实现并验证）：

```text
runtime/macos/
  bin/nvim              <- 本仓库 lumen-nvim 启动器
  bin/yazi              <- 本仓库 lumen-yazi 启动器
  bin/lcode             <- 本仓库 lumen-opencode 启动器
  bin/lumen-media       <- 本仓库媒体辅助程序
  bin/lumen-rich        <- 本仓库富媒体辅助程序
  nvim/bin/nvim         <- 目标 Mac 架构的真实 Neovim
  nvim/share/nvim/runtime/...
  yazi/yazi, yazi/ya    <- 目标 Mac 架构的真实 Yazi
  opencode/opencode    <- 固定上游及 Lumen 补丁构建的 Mac 程序
  integrations/        <- 共享配置、显示度量和 Lua 代码
  plugins/             <- 固定插件及 Mac 原生动态扩展
  fonts/, third-party/ <- 字体与许可记录
```

Neovim 插件锁在 integrations/nvim/plugins.lock.json，配置在 integrations/nvim/profile。
Linux runtime.lock.json 仅可参考共享资源出处，不得使用其中 Linux 二进制。
当前没有经过验证的 Mac runtime.lock 或自动组装脚本，应核验目标架构下载资源后补齐。

Lcode 固定上游、锁文件、补丁见 [OpenCode 构建说明](../../integrations/opencode/BUILD.md)。
其中完整构建命令是历史 Windows 路径；Mac 目标参数、干净依赖安装、原生库和退出行为待实际验证。

准备完整运行时后，开发启动命令为：

```sh
mkdir -p work/macos-dev-state
cargo run -p lumen-iced --locked -- \
  --runtime-dir "$PWD/runtime/macos" \
  --cwd "$PWD" \
  --state-file "$PWD/work/macos-dev-state/layout.json"
```

该命令本次未在 Mac 执行。默认用户状态在 ~/Library/Application Support/LumenIced；
编辑器和工具测试应另用隔离开发状态。

## 已有基础和未完成项

已有共享 Iced/core/media、portable PTY 的 POSIX shell 路径、无 .exe 工具路径、
隔离状态目录、.app/Contents/Resources/lumen 路径识别。

2026-11-02 早期 macOS 26 arm64 CI 有编译和 96 项 Rust 测试通过记录，
见 [PR #2 检查](https://github.com/Y-Deng/lumen-terminal/pull/2/checks)。
这是历史结果。当前工作区的 macOS 构建和桌面行为仍待真机验证。

下一步：

1. 当前代码实际 Mac 编译/单测，记录架构和工具链。
2. 原生运行时组装、基础 Shell、分屏/浮窗、终端退出。
3. Neovim/Yazi/Lcode、Retina/Metal、字体、键盘/中文 IME/剪贴板、图片公式滚动清理。
4. 验证 macOS 的 Poppler PDF 后端和后台进程清理。后端可从 PATH 或常见安装目录找到同位置的 `pdfinfo` 和 `pdftoppm`。
5. .app 打包、签名/公证、分发安装及端到端验收。

OS 实现在 crates/lumen-platform/src/macos，POSIX 共用代码在 unix，其余核心保持一份。
架构审查提出的进一步解耦仍是待办，不是本次已完成重构。
