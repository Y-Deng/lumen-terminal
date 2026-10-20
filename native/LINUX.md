# Lumen Iced 0.7.7 — Linux x86_64 预览版

从 `iced-native` 的 Windows Iced 0.7.6 基线继续开发，代码位于 `iced-linux`。
这是 Iced/wgpu 原生应用；运行不需要 Node.js、Tauri、WebView 或浏览器。
本轮证据及限制见仓库 `docs/conversation_reports/` 中的 Linux 移植报告。

## 运行

目标环境为 Ubuntu 24.04 x86_64 或 ABI 兼容的 Linux 桌面；支持 X11/Wayland。
WSL2 需要可用的 WSLg。使用 Linux 文件系统解压整个运行包：

```bash
tar -xzf Lumen-Iced-0.7.7-linux-x64.tar.gz
cd Lumen-Iced-0.7.7-linux-x64
./lumen-iced
```

程序需要图形会话和 Vulkan/OpenGL 驱动。Ubuntu 依赖可按需安装：

```bash
sudo apt install libxkbcommon0 libxkbcommon-x11-0 libx11-6 libwayland-client0 \
  libvulkan1 libgl1 mesa-vulkan-drivers poppler-utils
```

`poppler-utils` 提供 `/usr/bin/pdfinfo` 和 `/usr/bin/pdftoppm`，用于 PDF 预览。
wl-clipboard（Wayland）或 xclip（X11）可用于 Neovim 系统剪贴板。
Neovim/Yazi、插件、中文字体随包提供；无需替换系统 Neovim/Yazi。
未验证所有发行版、GPU 驱动或桌面环境；本包不是静态链接的通用 AppImage。

WSLg 若没有继承显示环境，在确认相应 socket 存在后使用：

```bash
DISPLAY=:0 ./lumen-iced
# 或 Wayland：
WAYLAND_DISPLAY=wayland-0 XDG_RUNTIME_DIR=/mnt/wslg/runtime-dir ./lumen-iced
```

可选桌面入口：`sh install.sh`，只在当前用户 `~/.local` 中建立链接、图标和菜单项。
确保桌面会话的 PATH 包含 `~/.local/bin`，不要移动已建立入口的运行目录。
脚本拒绝覆盖已有入口。

## 终端与富媒体

默认使用 `$SHELL` 的绝对可执行路径；无有效路径时使用 `/bin/bash`。
启动交互式 Shell，保留正常 Shell 配置和 job control。每个窗格有独立 PTY。
关闭窗格会结束该 Linux session 内的前台/后台任务。主动通过 `setsid` 脱离会话的
守护进程不属于清理范围；本功能不是安全沙箱或 cgroup 容器。需要 Linux 5.3+ 的 pidfd。

在 Lumen 中：

```bash
nvim "$LUMEN_HOME/examples/math.md"
nvim "$LUMEN_HOME/examples/inline.md"
nvim "/path/to/document.pdf"
nvim "/path/to/animation.gif"
yazi "/path/to/photos"
```

保留原生公式、图片/GIF/PDF、Kitty/SIXEL 已有实现与快捷键。
`Ctrl P` 后 `r/d` 分屏，`Alt N` 当前层新建窗格，`Alt F` 浮窗显隐，
`Ctrl P` 后 `e` 浮动/平铺，`Ctrl T` 后 `n/h/l` 管理工作区。
`Ctrl G` 切换快捷键透传；`Ctrl Shift C/V` 复制/粘贴；
`Ctrl Shift S` 显式保存布局。关闭运行任务前需确认；正常 `exit` 自动移除窗格，
非零退出保留末尾诊断。

默认隔离状态位于 `${XDG_STATE_HOME:-$HOME/.local/state}/lumen-iced/`：

- `layout.json`：只保存布局，不保存进程、命令或未保存编辑内容。
- `nvim-0.6/`：隔离 Neovim 配置、数据和缓存；已有个人修改不会被覆盖。
- `yazi/`：隔离配置与缓存，首次写入已展开的缓存路径和随包 MIME 插件。

Linux launcher 使用 `exec` 保留信号及退出码。PATH 注入只作用于 Lumen 子进程。
缺失随包工具/插件明确报错，不回退到宿主 Neovim/Yazi。
Yazi 文本打开规则使用随包 nvim；特殊图片/视频缩略图仍可能需要额外工具。
PDF 子进程在请求被取消或 helper 终止时结束；输入/栅格通过有大小上限的管道传输，
不创建会因取消请求而残留的 PDF 临时文件。
公式由 MiTeX/Typst 渲染，不依赖外部 TeX 安装。

真实操作系统键盘、中文 IME、多显示器 DPI 仍需人工验证。
原生基线未实现的完整 Kitty 扩展、TUI 鼠标协议及视频播放器未在本包新增。

## 从源码构建

需要 Rust 1.91+、C/C++ 构建工具、pkg-config，以及 Linux 桌面运行库。
在仓库根目录执行；下载均通过锁文件 SHA-256 校验：

```bash
python3 native/scripts/prepare-linux.py
cargo test --locked --manifest-path native/Cargo.toml -j 4
cargo clippy --locked --manifest-path native/Cargo.toml --all-targets -j 4 -- -D warnings
cargo build --release --locked --manifest-path native/Cargo.toml -j 4
node native/scripts/package-linux.mjs
```

Node.js 22+ 和 Python 3.12+ 仅用于准备/打包/验收。
准备和打包拒绝覆盖已有目录；可通过位置参数指定新的 staging 和输出目录。
运行时锁文件为 `native/runtime-linux.lock.json`；
34 个编辑器插件沿用 `native/integrations/nvim/plugins.lock.json`。
Neovim 0.12.6、Yazi 26.9.1；Noto CJK 字体及依赖许可证保留在包内。

## 验收与封包

```bash
node native/scripts/smoke.mjs ../Lumen-Iced-0.7.7-linux-x64/lumen-iced \
  ../Lumen-Iced-0.7.7-linux-x64 ../linux-acceptance-new
node native/scripts/verify.mjs ../Lumen-Iced-0.7.7-linux-x64/lumen-iced \
  ../Lumen-Iced-0.7.7-linux-x64 ../linux-acceptance-new
node native/scripts/seal.mjs ../Lumen-Iced-0.7.7-linux-x64 ../linux-acceptance-new
```

验收使用真实 Shell、PTY、Neovim/Yazi、wgpu 窗口和截图；操作由内部事件触发，
不能作为 OS 键盘/IME 的人工验证。使用全新验收目录。
封包要求验收、单元测试、Clippy、退出延迟和源码/二进制哈希对应一致。
输出 `.tar.gz` 与 `.sha256`。Windows 基线的验收结果不计作 Linux 结果。
