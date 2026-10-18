# Lumen Iced 0.2.0 — Windows 原生预览版

独立迁移分支 `iced-native`；不是稳定版的替换安装，也不是完成 Kitty 全兼容的声明。
稳定版仍是 `main` / `v0.10.0` 的 Tauri 程序，两者可以并存。

## 运行

完整解压 `Lumen-Iced-0.2.0-windows-x64.zip`，双击 `Lumen-Iced.exe`。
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

## Neovim 原生公式

直接输入 `nvim 文件.md` 或 `nvim 文件.tex`。随包隔离插件自动启用。
内置演示：`nvim "$env:LUMEN_HOME\examples\math.md"`。
在独立一行写 `$$\\frac{a+b}{c}$$`，或用单独的 `$$` / `\\[`、`\\]` 包住多行公式。
退出插入模式后自动排版；插入、命令行、可视模式显示源码，方便编辑。
`:LumenToggle` 开关预览，`:LumenRefresh` 强制刷新。

支持常用分式、根号、积分、求和、上下标与矩阵，使用 MiTeX → Typst → RGBA → wgpu，
整个链路为 Rust，不依赖 WebView、浏览器、TeX 安装或网络。数学字体已内嵌。
当前只识别独立展示公式，不识别正文内 `$...$`；不是完整 LaTeX 宏包兼容层。
代码围栏中的公式不渲染。未知语法、超长公式或渲染失败时保持源码可见。
每个公式最多 4096 字节，不执行宏定义，不读取公式中引用的外部文件。
按键与窗口尺寸变化会立即隐藏旧覆盖层，后台排版结果只在对应的新视口上显示。

## 实现边界

- Iced 0.14 + wgpu，alacritty_terminal 0.25.1，portable-pty 0.9 + 固定 Microsoft ConPTY。
- Kitty：inline RGB/RGBA/PNG、zlib、分块传输、查询、placement ID、删除。
- Kitty 动画：帧追加/编辑、基础帧与背景、偏移、透明混合/替换、帧合成、删除帧、
  停止/加载/循环、有限循环与帧间隔。最多 128 帧；像素与缓存均有配额。
- SIXEL：RGB 调色板、重复、尺寸；同锚点重绘支持客户端驱动的动画。
  SIXEL 本身不包含 Kitty 那样的独立帧计时器，连续播放由输出工具控制。
- 两类图片跟随换行、自动折行、上下滚动、插入/删除行；局部滚动区域会切片裁剪。
  主屏幕图片可在滚动历史中查看，备用屏幕图片在应用退出时清除，不影响主屏幕图片。
- 窗格列数改变时会清除旧图片放置，保留 Kitty 图像数据，等待 TUI 重绘。
  Yazi 会随 PTY 尺寸变化重绘；任意静态图片在字符重排后的精确位置恢复尚未实现。
- 浮动/平铺不重启 Shell；布局 JSON 不包含可执行命令。

尚未完成：视频播放器、Kitty Unicode 占位符/文件与共享内存传输/主题索引像素、
完整裁剪与负层规则/所有删除选择器/按图像编号寻址、SIXEL HLS/完整背景与 DECSDM 语义、
TUI 鼠标协议、完整终端键盘协议。这里不是“完整兼容 Kitty/SIXEL”的声明。
局部擦除当前采用保守图片清理；宽度重排边界如上。
真实 OS 中文输入法、多显示器 DPI、不同 GPU 驱动仍需手测；Linux/macOS 未构建验证。

## 开发与验证

在项目根目录，准备与稳定版一致的固定 ConPTY：

```powershell
node scripts/prepare-windows-runtime.mjs
cargo test --locked --manifest-path native/Cargo.toml
cargo clippy --locked --manifest-path native/Cargo.toml --all-targets -- -D warnings
cargo build --release --locked --manifest-path native/Cargo.toml
```

先打包生成独立原生运行目录（其中含原生 Neovim 插件），开发运行使用该目录：

```powershell
native/target/release/lumen-iced.exe --runtime-dir ../Lumen-Iced-0.2.0-windows-x64
```

可选参数：`--cwd DIR`、`--state-file FILE`。验收参数 `--self-test NEW_DIR` 只接受一个
不存在的新目录，生成自有测试文件、真实 PTY 记录、wgpu 截图和 `result.json`。
验收使用程序内部事件和 PTY 输入，不是桌面键盘/IME 自动化。
以 `result.json` 中 `failure: null` 为成功标准；GUI 子系统的退出码不能代替该检查。
建议用等待 GUI 进程结束并校验报告的入口，例如：

```powershell
node native/scripts/smoke.mjs native/target/release/lumen-iced.exe ../Lumen-Iced-0.2.0-windows-x64 ../../work/iced-acceptance-new
```

打包是独立操作，拒绝覆盖已有发布目录：

```powershell
node native/scripts/package.mjs ../Lumen-0.10.0-windows-x64 ../Lumen-Iced-0.2.0-windows-x64
node native/scripts/smoke.mjs ../Lumen-Iced-0.2.0-windows-x64/Lumen-Iced.exe ../Lumen-Iced-0.2.0-windows-x64 ../../work/iced-acceptance-final
node native/scripts/verify.mjs ../Lumen-Iced-0.2.0-windows-x64/Lumen-Iced.exe ../Lumen-Iced-0.2.0-windows-x64 ../../work/iced-acceptance-final
node native/scripts/seal.mjs ../Lumen-Iced-0.2.0-windows-x64 ../../work/iced-acceptance-final
```

输出的 SHA-256 清单覆盖便携包文件；`Cargo.lock` 固定原生依赖；原生测试不能替代稳定版测试。
稳定 GitHub 备份的核验记录见 `docs/GITHUB_BASELINE_VERIFICATION.md`。

新增回归包括真实 Neovim 公式/编辑/浮动/滚动/退出，以及真实 ConPTY Kitty 动画与两种协议的图片回滚显示。
测试截图和结果随便携包放在 `test-evidence`，具体覆盖范围见结果 JSON。
