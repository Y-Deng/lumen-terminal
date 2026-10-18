# Lumen Iced 0.1.0 — Windows 原生预览版

独立迁移分支 `iced-native`；不是稳定版的替换安装，也不是完成 Kitty 全兼容的声明。
稳定版仍是 `main` / `v0.10.0` 的 Tauri 程序，两者可以并存。

## 运行

完整解压 `Lumen-Iced-0.1.0-windows-x64.zip`，双击 `Lumen-Iced.exe`。
不要只复制 EXE。需要 Windows x64、可用的 wgpu 图形后端；目前仅在开发机验收。
在 PowerShell 中直接输入 `nvim 文件名` 或 `yazi 文件夹`。
Yazi 用 `j/k` 或方向键选择图片，`q` 退出；本版通过实际终端协商使用 SIXEL 预览。
自带 Neovim 0.12.6 和 Yazi 26.9.1，延续隔离启动器，不读取系统 Neovim/Yazi 配置。
普通 PowerShell 仍正常加载用户的 Shell profile；验收模式才使用 `-NoProfile`。

## 键盘和窗口

模式快捷键是“先按组合键，再按字母”，不是所有键一起按。`Esc` / `Enter` 返回普通模式。

| 操作 | 快捷键 |
| --- | --- |
| 左右 / 上下分屏 | `Ctrl P`，然后 `r` / `d` |
| 方向切换窗格 | `Ctrl P`，然后 `h/j/k/l` 或方向键 |
| 当前窗格浮动 / 平铺 | `Ctrl P`，然后 `e` |
| 显示 / 隐藏浮窗组 | `Alt F`，或 `Ctrl P` 后 `w`；尚无浮窗时创建一个 |
| 当前窗格放大 / 还原 | `Ctrl P`，然后 `f` |
| 关闭窗格 | `Ctrl P`，然后 `x`，再确认；成功执行 `exit` 自动移除窗格 |
| 新建 / 上一个 / 下一个 / 关闭工作区 | `Ctrl T`，然后 `n/h/l/x` |
| 调整大小 | `Ctrl N`，然后 `h/k/-` 缩小、`j/l/+` 增大；这是简化版缩放规则 |
| 移动 | `Ctrl H`，然后方向键；平铺交换相邻窗格，浮窗改变位置 |
| 快捷键透传 / 解锁 | `Ctrl G`；编辑器需要 Ctrl P 等按键时使用 |
| 复制 / 粘贴 | 鼠标选中后 `Ctrl Shift C` / `Ctrl Shift V` |
| 保存布局 | `Ctrl Shift S` |

浮窗顶部可拖动，底部可调整大小。分屏、浮动、标签切换都保留同一 PTY/进程。
最多 8 个终端、8 个工作区。与 Zellij 的默认键位尽量相近，但不是完整复刻。
窗口关闭、窗格关闭都会确认；关闭会终止该窗格的进程树，请先保存编辑内容。

布局只在主动保存时写入 `%LOCALAPPDATA%\LumenIced\layout.json`。
启动时恢复窗口结构并创建新 Shell，**不会恢复内存中的进程、命令或未保存的编辑内容**。
损坏/超限布局不会执行任何命令，不会覆盖稳定版配置。

## 实现边界

- 原生 Iced 0.14 + wgpu，自定义终端 Widget；无 WebView、HTML、JS 渲染依赖。
- alacritty_terminal 0.25.1 负责字符网格、ANSI/VT 状态与滚动历史。
- portable-pty 0.9 + 固定的 Microsoft ConPTY；独立有界读写队列，按窗格管理 Job Object。
- 初版静态 Kitty：inline RGB/RGBA/PNG、分块传输、基本查询、放置、按 ID 删除。
- 初版 SIXEL：RGB 调色板、重复、光栅尺寸；已验证 Yazi PNG/JPEG 预览与退出清理。
- 浮动/平铺只是改变显示位置，不重启 Shell。独立布局 JSON 不包含可执行命令。

尚未完成：公式原生排版/Neovim 公式覆盖层、视频、Kitty 动画/Unicode 占位符/文件与
共享内存传输/压缩/复杂裁剪、多 placement、完整负层规则、SIXEL HLS/透明背景语义、
图片跟随复杂滚动区域、TUI 鼠标协议、完整终端键盘协议。滚动历史时暂时隐藏图片；
清屏/局部擦除采用保守清理规则。不要据此判定稳定版的图片协议功能已经全部迁移。
Neovim 的 Web 公式插件在原生版不会启用，LaTeX 源码仍可正常编辑，不会被隐藏。
输入法接口已经接线，但真实 OS 中文输入法、多显示器 DPI、GPU 驱动兼容性仍需手测。
Linux/macOS 本阶段未构建和验证。

## 开发与验证

在项目根目录，准备与稳定版一致的固定 ConPTY：

```powershell
node scripts/prepare-windows-runtime.mjs
cargo test --locked --manifest-path native/Cargo.toml
cargo clippy --locked --manifest-path native/Cargo.toml --all-targets -- -D warnings
cargo build --release --locked --manifest-path native/Cargo.toml
```

开发运行可以复用完整稳定便携包的工具目录，不修改它：

```powershell
native/target/release/lumen-iced.exe --runtime-dir ../Lumen-0.10.0-windows-x64
```

可选参数：`--cwd DIR`、`--state-file FILE`。验收参数 `--self-test NEW_DIR` 只接受一个
不存在的新目录，生成自有测试文件、真实 PTY 记录、wgpu 截图和 `result.json`。
验收使用程序内部事件和 PTY 输入，不是桌面键盘/IME 自动化。
以 `result.json` 中 `failure: null` 为成功标准；GUI 子系统的退出码不能代替该检查。
建议用等待 GUI 进程结束并校验报告的入口，例如：

```powershell
node native/scripts/smoke.mjs native/target/release/lumen-iced.exe ../Lumen-0.10.0-windows-x64 ../../work/iced-acceptance-new
```

打包是独立操作，拒绝覆盖已有发布目录：

```powershell
node native/scripts/package.mjs ../Lumen-0.10.0-windows-x64 ../Lumen-Iced-0.1.0-windows-x64
```

输出的 SHA-256 清单覆盖便携包文件；`Cargo.lock` 固定原生依赖；原生测试不能替代稳定版测试。
稳定 GitHub 备份的核验记录见 `docs/GITHUB_BASELINE_VERIFICATION.md`。

后续建议顺序：补齐终端输入/鼠标与图片锚定 → 原生公式渲染 → 更完整 Kitty/SIXEL → 跨平台。
