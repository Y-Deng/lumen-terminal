# Lumen Rune for macOS

在 Finder 中双击 `Lumen Rune.app` 即可启动。每个窗格运行独立的交互式 shell。默认使用 `$SHELL`，未指定时使用 `/bin/zsh`。在窗格中输入 `nvim` 或 `yazi` 可启动随包工具，输入 `nvim 文件.pdf` 可阅读 PDF。用 PgDn/PgUp 或 n/p 翻页。按 ⌘, 打开设置，按 Ctrl+Shift+C 复制当前屏幕，按 Ctrl+Shift+V 粘贴。Ctrl+C 发送终端中断。

在 Finder 启动时，如果没有指定 `LC_ALL`、`LC_CTYPE` 或 `LANG`，Lumen 会为新窗格设置 UTF-8 字符编码。可用 `locale charmap` 查看当前编码。若旧窗口的中文文件名显示为问号，运行 `export LC_CTYPE=en_US.UTF-8`，或保存工作后退出并重新打开新版应用。

在 Lumen 的 zsh 窗格里，个人启动配置加载完成后，应用会在首次提示符出现时把随包工具目录放回 PATH 首位。若 PDF 和 Markdown 公式都没有预览，可在 Neovim 中运行 `:echo v:progpath exists(':LumenRefresh')`。随包版本的路径位于 `Lumen Rune.app/Contents/Resources/lumen/nvim/bin/`，命令检查结果为 `2`。已打开的旧 shell 可以用 `"$LUMEN_HOME/bin/nvim" 文件名` 直接启动带预览的编辑器。

## 从源码构建

在 Mac 上安装 Xcode Command Line Tools、Git、Node.js 22+、rustup 和 Python 3.12 或更新版本。从仓库根目录执行以下命令。首次构建需要联网。

```sh
rustup toolchain install 1.99.1 1.91.1 --component rustfmt --component clippy
python3.12 platforms/macos/package.py
open "dist/Lumen Rune.app"
```

打包器使用锁定的 Rust 工具链，按当前机器架构构建 release，校验 Neovim 0.12.6、Yazi 26.9.1、34 个 Neovim 插件、字体和 Yazi MIME 插件的 SHA-256，然后生成本地 ad-hoc 签名。产物位于 `dist/Lumen Rune.app`，可整体移动。指定新的输出路径可保留不同构建，例如 `python3.12 platforms/macos/package.py "work/build-2/Lumen Rune.app"`。打包器要求目标路径不存在。

Rune 主程序位于 `Contents/MacOS/lumen-rune`。运行 `python3.12 platforms/macos/package.py --iced` 可单独生成兼容版 `dist/Lumen Iced.app`。编辑器、文件管理器、解码器、插件、字体和第三方声明位于 `Contents/Resources/lumen`。可单独运行 `python3.12 platforms/macos/prepare-macos.py` 准备资源。下载缓存在 `runtime/downloads/`。Rune 设置和布局保存在 `~/Library/Application Support/LumenRune/`，共享编辑器状态保存在 `~/Library/Application Support/LumenIced/`。

## 本机验收

```sh
npm run check
npm run test:rune
cargo test --workspace --locked
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
python3.12 platforms/macos/verify.py "dist/Lumen Rune.app" work/mac-acceptance-1
```

最后一条命令需要已登录的桌面和新的证据目录。它检查签名、启动器隔离和 LazyVim，随后通过系统启动服务打开应用，用真实 zsh 检查中文命令回显和中文文件名，通过普通 `nvim` 命令分别启动两个 Neovim 进程，验证 PDF 的两个页面及 Markdown 的行内公式，在第二个窗格启动 Yazi，最后关闭窗口并检查两个 shell 已退出。截图和结果在证据目录的 `gui/` 下。窗口测试使用程序输入和隔离的 shell 环境。

PDF 由隔离解码进程中的 Core Graphics 绘制，保留裁切框、页面旋转和 96 DPI 逻辑尺寸，位图最长边为 2048 像素。解码器限制 CPU 时间、输出文件大小和运行时长，并定期检查物理内存用量。关闭窗格时会清理同一 PTY 会话内可控制的前后台作业；主动调用 `setsid` 脱离会话的守护进程独立运行。

Apple Silicon 的既有验收对应早期主线。当前整合候选尚未在 Mac 上验证。`verify.py` 还会检查辅助程序权限、纯栅格回退以及真实 LazyVim 的局部焦点与禅模式。用 `plutil -extract LumenBuildVersion raw "dist/Lumen Rune.app/Contents/Info.plist"` 核对完整开发版本。此包不含 Windows 的 Lcode。Intel 架构已有下载锁定值，仍需 Intel 真机验证。Developer ID 签名、公证、物理键盘与中文输入法、多显示器缩放仍待验收。[验收记录](../../EVIDENCE.md)
